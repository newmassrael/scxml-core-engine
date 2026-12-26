// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// sce/forge/queue_rings.h — the rings of ADR 0157 D3 for C++: a bounded FIFO
// that declares what a push into it does when it is full, may be closed, and
// counts what it lost. The table of ADR 0157 D1 is written once, in
// `detail::RingTable`, and its operations once, in `detail::RingFront`, over
// a lock the row chooses:
//
//   SequentialRing<T, N, P, C>        the table in the one context that owns the
//   SequentialRingOver<T, P, C>       queue (`<sce:sharing>owner</sce:sharing>`),
//                                     with no lock and no atomic access:
//                                     wait-free on both sides.
//   LockedRing<T, N, P, C, Lock>      the table under one lock, for any number of
//   LockedRingOver<T, P, C, Lock>     contexts: blocking on both sides. `Lock` is
//                                     any BasicLockable the generated module
//                                     names: `std::mutex` on a hosted target,
//                                     a critical section on a single core. This
//                                     header takes no lock of its own, so it
//                                     includes no thread library.
//
// The first of each pair holds its `N` slots itself; the `Over` form is made
// over slots its caller lends (ADR 0157 D3, "Storage the caller lends"), an
// array of `RingSlot<T>` of any length, holding up to a capacity given at run
// time from one to that length.
//
// `P` is the policy (`OnFull`) and `C` whether the queue has a close; both are
// the document's, so a queue offers only what its document declared: `close()`
// only when it closes, `lost()` only when it can lose.
//
// Every outcome hands its element back (D1, "Hand-back, never disposal"), in
// the idiom every queue of sce/forge/queue.h keeps: `try_push(T&&)` leaves an
// element the queue did not take in the caller's argument. A refused, dropped
// or closed-out push leaves the argument as it was; an evicting push takes the
// argument's element and leaves the oldest in its place.
//
//   try_push(T&&) -> RingPush      Pushed moves the element in; Full, Dropped
//                                  and Closed leave the argument as it was;
//                                  Evicted leaves the oldest element in it.
//   try_pop() -> RingPopAnswer<T>  Popped with the element, or Empty, or
//                                  Closed once the queue is closed and holds
//                                  nothing.
//   close()                        every later push answers Closed; a second
//                                  close changes nothing.
//   lost()                         how many elements were dropped or evicted,
//                                  saturating at the largest count.
//   drain(into)                    the teardown: hands every element still
//                                  held to `into`, oldest first.
//   capacity()                     the most elements the queue holds.
//
// No heap, no threads, no global state (SCE_FORGE.md, section 2.1). The
// constructors of the rings that hold their slots are `constexpr` (where the
// lock's is), so such a queue in static storage is constant-initialised.
// Nothing but the table runs under the locked ring's lock: a move of one
// element and a few words, and no caller code; the drain hands each element to
// its caller outside the lock.

#ifndef SCE_CPP_SCE_FORGE_QUEUE_RINGS_H
#define SCE_CPP_SCE_FORGE_QUEUE_RINGS_H

#include <cstddef>
#include <cstdint>
#include <memory>
#include <new>
#include <optional>
#include <type_traits>
#include <utility>

#include "sce/forge/queue.h"

namespace SCE::Forge::Queue {

/// What a push into a full queue does (`<sce:on-full>`).
enum class OnFull : std::uint8_t {
    /// The push is refused, and its element stays with the caller (`refuse`).
    Refuse,
    /// The push's element is dropped: it stays with the caller and is counted
    /// lost (`drop-newest`).
    DropNewest,
    /// The push's element is taken, and the oldest is evicted into the
    /// caller's argument and counted lost (`evict-oldest`).
    EvictOldest,
};

/// What a push answers. A queue answers only the ones its policy and its
/// close produce: Pushed always, one of Full, Dropped and Evicted by its
/// policy, and Closed only when it has a close.
enum class RingPush : std::uint8_t { Pushed, Full, Dropped, Evicted, Closed };

/// What a pop answers. Closed comes only once the queue is closed and holds
/// nothing, and from then on it is the only answer.
enum class RingPop : std::uint8_t { Popped, Empty, Closed };

/// A pop's answer: its `status`, and the element when that is `Popped`.
template <typename T> struct RingPopAnswer {
    RingPop status;
    std::optional<T> value;
};

/// The storage of one element of a ring. An array of these that a caller
/// lends holds no element until a queue moves one in, and needs no
/// initialisation of its own.
template <typename T> using RingSlot = detail::Slot<T>;

namespace detail {

/// D1's state over `slot_count` slots, holding up to `capacity` of them: the
/// elements are the `length_` slots from `start_`, wrapping at the end of the
/// run. Nothing here excludes anything; `RingFront` adds the lock.
template <typename T, OnFull P> class RingTable {
    static_assert(std::is_nothrow_move_constructible_v<T> && std::is_nothrow_destructible_v<T>,
                  "a queue's element must be nothrow-move-constructible and nothrow-destructible");

public:
    /// An empty table; `1 <= capacity <= slot_count` is the caller's to hold.
    constexpr RingTable(Slot<T> *slots, std::size_t slot_count, std::size_t capacity) noexcept
        : slots_(slots), slot_count_(slot_count), capacity_(capacity), start_(0), length_(0), lost_(0), closed_(false) {
    }

    RingTable(const RingTable &) = delete;
    RingTable &operator=(const RingTable &) = delete;

    /// What the queue still holds is destroyed with it; lent slots stay the
    /// caller's.
    ~RingTable() {
        while (length_ > 0) {
            slots_[start_].value_.~T();
            start_ = after(start_);
            --length_;
        }
    }

    constexpr std::size_t capacity() const noexcept {
        return capacity_;
    }

    /// D1's push(v). An element the queue does not take is left in `value`;
    /// an evicting push leaves the oldest element there.
    RingPush push(T &value) noexcept {
        if (closed_) {
            return RingPush::Closed;
        }
        if (length_ < capacity_) {
            ::new (static_cast<void *>(std::addressof(slots_[at(length_)].value_))) T(std::move(value));
            ++length_;
            return RingPush::Pushed;
        }
        if constexpr (P == OnFull::Refuse) {
            return RingPush::Full;
        } else if constexpr (P == OnFull::DropNewest) {
            count_loss();
            return RingPush::Dropped;
        } else {
            // The oldest goes to the caller and the start moves on by one; the
            // new element takes the slot after the newest, so no other element
            // moves. At a capacity of every slot that slot is the oldest one's
            // own, emptied first.
            T incoming(std::move(value));
            T &oldest = slots_[start_].value_;
            give_back(value, std::move(oldest));
            oldest.~T();
            start_ = after(start_);
            ::new (static_cast<void *>(std::addressof(slots_[at(length_ - 1)].value_))) T(std::move(incoming));
            count_loss();
            return RingPush::Evicted;
        }
    }

    /// D1's pop(). The slot is left holding no object, so the queue keeps no
    /// copy of an element that left it.
    RingPopAnswer<T> pop() noexcept {
        std::optional<T> oldest = take();
        if (!oldest.has_value()) {
            return RingPopAnswer<T>{closed_ ? RingPop::Closed : RingPop::Empty, std::nullopt};
        }
        return RingPopAnswer<T>{RingPop::Popped, std::move(oldest)};
    }

    /// The oldest element, moved out of the queue, or nothing when it holds
    /// none: a pop's step, and the drain's.
    std::optional<T> take() noexcept {
        if (length_ == 0) {
            return std::nullopt;
        }
        T &stored = slots_[start_].value_;
        std::optional<T> value(std::move(stored));
        stored.~T();
        start_ = after(start_);
        --length_;
        return value;
    }

    /// D1's close().
    void close() noexcept {
        closed_ = true;
    }

    /// The elements lost, saturating at the largest count.
    std::uint64_t lost() const noexcept {
        return lost_;
    }

private:
    /// The slot after `slot`, wrapping at the end of the run.
    std::size_t after(std::size_t slot) const noexcept {
        return slot + 1 == slot_count_ ? 0 : slot + 1;
    }

    /// The slot `offset` places after the oldest element's, with no sum that
    /// can overflow.
    std::size_t at(std::size_t offset) const noexcept {
        const std::size_t to_end = slot_count_ - start_;
        return offset >= to_end ? offset - to_end : start_ + offset;
    }

    void count_loss() noexcept {
        if (lost_ != UINT64_MAX) {
            ++lost_;
        }
    }

    Slot<T> *slots_;
    std::size_t slot_count_;
    std::size_t capacity_;
    std::size_t start_;
    std::size_t length_;
    std::uint64_t lost_;
    bool closed_;
};

/// The lock of a ring one context owns: it excludes nothing, and costs
/// nothing.
struct NoLock {
    constexpr void lock() const noexcept {}

    constexpr void unlock() const noexcept {}
};

/// Holds `Lock` for the scope it lives in: `std::lock_guard` without the
/// thread library that declares it.
template <typename Lock> class Hold {
public:
    explicit Hold(Lock &lock) : lock_(lock) {
        lock_.lock();
    }

    ~Hold() {
        lock_.unlock();
    }

    Hold(const Hold &) = delete;
    Hold &operator=(const Hold &) = delete;

private:
    Lock &lock_;
};

/// The `N` slots of a ring that holds its own. A base of the ring, so it is
/// built before the table that points into it.
template <typename T, std::size_t N> struct OwnSlots {
    static_assert(N > 0, "a queue's capacity must be at least one element");

    Slot<T> slots_[N];
};

/// The operations of a ring, each one step of the table inside one critical
/// section of `Lock`, written once for every ring.
template <typename T, OnFull P, bool Closable, typename Lock> class RingFront {
public:
    RingFront(const RingFront &) = delete;
    RingFront &operator=(const RingFront &) = delete;

    /// The most elements the queue holds.
    constexpr std::size_t capacity() const noexcept {
        return table_.capacity();
    }

    /// D1's push(v); see the top of this header for what `value` holds after.
    RingPush try_push(T &&value) {
        const Hold<Lock> hold(lock_);
        return table_.push(value);
    }

    /// D1's pop().
    RingPopAnswer<T> try_pop() {
        const Hold<Lock> hold(lock_);
        return table_.pop();
    }

    /// D1's close(): every later push answers Closed. A second close changes
    /// nothing.
    template <bool C = Closable, std::enable_if_t<C, int> = 0> void close() {
        const Hold<Lock> hold(lock_);
        table_.close();
    }

    /// How many elements the queue dropped or evicted, saturating, read inside
    /// the section, so the count is linearizable with the pushes that change it.
    template <OnFull Q = P, std::enable_if_t<Q != OnFull::Refuse, int> = 0> std::uint64_t lost() const {
        const Hold<Lock> hold(lock_);
        return table_.lost();
    }

    /// D1's drain(): the teardown, which hands every element still held to
    /// `into`, oldest first. Each element leaves the queue inside the section
    /// and reaches `into` outside it, so `into` runs under no lock.
    template <typename F> void drain(F &&into) {
        while (std::optional<T> held = take()) {
            into(std::move(*held));
        }
    }

protected:
    constexpr RingFront(Slot<T> *slots, std::size_t slot_count, std::size_t capacity) noexcept
        : lock_(), table_(slots, slot_count, capacity) {}

    ~RingFront() = default;

private:
    std::optional<T> take() {
        const Hold<Lock> hold(lock_);
        return table_.take();
    }

    mutable Lock lock_;
    RingTable<T, P> table_;
};

/// Whether `capacity` elements fit `slot_count` lent slots at `slots`.
template <typename T> bool lent_fits(const Slot<T> *slots, std::size_t slot_count, std::size_t capacity) noexcept {
    return slots != nullptr && capacity >= 1 && capacity <= slot_count;
}

}  // namespace detail

// ───────────────────────────── Sequential ring ─────────────────────────────

/// The `bounded` row of an `owner` queue (ADR 0157 D3) over `N` slots of its
/// own: the table run in the one context that owns the queue, with no lock and
/// no atomic access, so both sides are wait-free. Two contexts that use one at
/// once are a data race.
template <typename T, std::size_t N, OnFull P, bool Closable>
class SequentialRing : private detail::OwnSlots<T, N>, public detail::RingFront<T, P, Closable, detail::NoLock> {
    using Front = detail::RingFront<T, P, Closable, detail::NoLock>;

public:
    /// The most elements the queue holds.
    static constexpr std::size_t kCapacity = N;
    /// What a push into the full queue does.
    static constexpr OnFull kOnFull = P;
    /// Whether the queue has a close.
    static constexpr bool kClosable = Closable;

    constexpr SequentialRing() noexcept : detail::OwnSlots<T, N>(), Front(this->slots_, N, N) {}
};

/// The sequential ring over slots its caller lends.
template <typename T, OnFull P, bool Closable>
class SequentialRingOver : public detail::RingFront<T, P, Closable, detail::NoLock> {
    using Front = detail::RingFront<T, P, Closable, detail::NoLock>;

    /// Keeps the constructor callable only through `over`.
    struct Token {
        explicit Token() = default;
    };

public:
    /// What a push into the full queue does.
    static constexpr OnFull kOnFull = P;
    /// Whether the queue has a close.
    static constexpr bool kClosable = Closable;

    /// An empty queue over the `slot_count` slots at `slots`, holding up to
    /// `capacity` elements, or nothing when `capacity` is not from one to
    /// `slot_count`. The slots must outlive the queue.
    static std::optional<SequentialRingOver> over(RingSlot<T> *slots, std::size_t slot_count,
                                                  std::size_t capacity) noexcept {
        if (!detail::lent_fits(slots, slot_count, capacity)) {
            return std::nullopt;
        }
        return std::optional<SequentialRingOver>(std::in_place, Token{}, slots, slot_count, capacity);
    }

    SequentialRingOver(Token, RingSlot<T> *slots, std::size_t slot_count, std::size_t capacity) noexcept
        : Front(slots, slot_count, capacity) {}
};

// ─────────────────────────────── Locked ring ───────────────────────────────

/// The `bounded` row of a `shared` queue that drops, evicts or closes (ADR
/// 0157 D3) over `N` slots of its own: the table under one `Lock`, for any
/// number of contexts. Progress is `blocking` on both sides: a holder stopped
/// inside the section stops the others, so where the lock is a mutex no side
/// may be an interrupt handler.
template <typename T, std::size_t N, OnFull P, bool Closable, typename Lock>
class LockedRing : private detail::OwnSlots<T, N>, public detail::RingFront<T, P, Closable, Lock> {
    using Front = detail::RingFront<T, P, Closable, Lock>;

public:
    /// The most elements the queue holds.
    static constexpr std::size_t kCapacity = N;
    /// What a push into the full queue does.
    static constexpr OnFull kOnFull = P;
    /// Whether the queue has a close.
    static constexpr bool kClosable = Closable;

    constexpr LockedRing() noexcept : detail::OwnSlots<T, N>(), Front(this->slots_, N, N) {}
};

/// The locked ring over slots its caller lends.
template <typename T, OnFull P, bool Closable, typename Lock>
class LockedRingOver : public detail::RingFront<T, P, Closable, Lock> {
    using Front = detail::RingFront<T, P, Closable, Lock>;

    /// Keeps the constructor callable only through `over`.
    struct Token {
        explicit Token() = default;
    };

public:
    /// What a push into the full queue does.
    static constexpr OnFull kOnFull = P;
    /// Whether the queue has a close.
    static constexpr bool kClosable = Closable;

    /// An empty queue over the `slot_count` slots at `slots`, holding up to
    /// `capacity` elements, or nothing when `capacity` is not from one to
    /// `slot_count`. The slots must outlive the queue.
    static std::optional<LockedRingOver> over(RingSlot<T> *slots, std::size_t slot_count,
                                              std::size_t capacity) noexcept {
        if (!detail::lent_fits(slots, slot_count, capacity)) {
            return std::nullopt;
        }
        return std::optional<LockedRingOver>(std::in_place, Token{}, slots, slot_count, capacity);
    }

    LockedRingOver(Token, RingSlot<T> *slots, std::size_t slot_count, std::size_t capacity) noexcept
        : Front(slots, slot_count, capacity) {}
};

}  // namespace SCE::Forge::Queue

#endif  // SCE_CPP_SCE_FORGE_QUEUE_RINGS_H
