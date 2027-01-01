// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The evaluator of a suite image's instructions and matchers (docs/adr/0242,
// D4): one over the closed set of docs/SCE_SUITE_IMAGE.md, with the meaning the
// generated C++ of the same document has. An expression that fails (an
// arithmetic overflow, a division by zero, an index out of range, a value past
// its bound) throws EvalFailure, which the statement around it answers.

#ifndef SCE_CPP_TEST_IMAGE_EVAL_H
#define SCE_CPP_TEST_IMAGE_EVAL_H

#include <cmath>
#include <cstddef>
#include <cstdint>
#include <limits>
#include <map>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

#include "sce/forge/algorithm.h"
#include "sce/forge/optional.h"
#include "test/Image.h"
#include "test/ImageValue.h"

namespace SCE::Test::Image {

/// An expression that has no value, and why.
class EvalFailure : public std::runtime_error {
public:
    using std::runtime_error::runtime_error;
};

/// What an evaluation reads: the variables of a machine, the names its blocks
/// bind, the data of the event it takes, and what a template is applied to.
struct Scope {
    std::map<std::string, Datum> variables;
    /// The names bound inside a block or a template, innermost last.
    std::vector<std::pair<std::string, Datum>> locals;
    /// `_event.data`, Null where no message is held.
    Datum payload;
    /// The value a matcher is asked about.
    Datum subject;

    const Datum *local(const std::string &name) const {
        for (auto each = locals.rbegin(); each != locals.rend(); ++each) {
            if (each->first == name) {
                return &each->second;
            }
        }
        return nullptr;
    }
};

/// What an evaluation asks of the machine it evaluates in.
class EvalHost {
public:
    virtual ~EvalHost() = default;

    /// `In(state)`.
    virtual bool in(const std::string &state) = 0;
    /// A send id no other send of the session has.
    virtual std::string freshSendId() = 0;
    /// The statements of a guarded condition that failed.
    virtual void failed(const std::vector<Stmt> &statements) = 0;
};

namespace detail {

/// `bits` held to the width of `bitsWide`, extended by its sign or by zeros, as
/// the 64 bits a value holds.
inline std::uint64_t held(std::uint64_t bits, std::uint8_t bitsWide, bool isSigned) {
    if (bitsWide == 0 || bitsWide >= 64) {
        return bits;
    }
    const std::uint64_t mask = (std::uint64_t{1} << bitsWide) - 1;
    const std::uint64_t low = bits & mask;
    if (isSigned && (low >> (bitsWide - 1)) != 0) {
        return low | ~mask;
    }
    return low;
}

inline bool isNumber(const Datum &value) {
    return value.kind == Kind::Int || value.kind == Kind::Enum;
}

/// Whether two values are the same: numbers by their number, a union by its
/// case and its record, everything else as it is.
inline bool same(const Datum &left, const Datum &right) {
    if (isNumber(left) && isNumber(right)) {
        const bool leftNegative = left.flag && static_cast<std::int64_t>(left.number) < 0;
        const bool rightNegative = right.flag && static_cast<std::int64_t>(right.number) < 0;
        return left.number == right.number && leftNegative == rightNegative;
    }
    if (left.kind != right.kind) {
        return false;
    }
    if (left.items.size() != right.items.size()) {
        return false;
    }
    for (std::size_t i = 0; i < left.items.size(); ++i) {
        if (!same(left.items[i], right.items[i])) {
            return false;
        }
    }
    return left.kind == Kind::Union ? left.text == right.text
                                    : left.flag == right.flag && left.real == right.real && left.text == right.text &&
                                          left.octets == right.octets;
}

inline std::size_t characters(const std::string &text) {
    std::size_t count = 0;
    for (const char byte : text) {
        count += (static_cast<unsigned char>(byte) & 0xC0) != 0x80 ? 1 : 0;
    }
    return count;
}

inline const Datum *member(const Datum &of, const std::string &name) {
    for (std::size_t i = 0; i < of.names.size() && i < of.items.size(); ++i) {
        if (of.names[i] == name) {
            return &of.items[i];
        }
    }
    return nullptr;
}

/// Calls `checked` of the integer type of `bits` and `isSigned`.
template <typename Call> std::uint64_t atWidth(std::uint8_t bits, bool isSigned, Call &&call) {
    switch (bits) {
    case 8:
        return isSigned ? call(std::int8_t{}) : call(std::uint8_t{});
    case 16:
        return isSigned ? call(std::int16_t{}) : call(std::uint16_t{});
    case 32:
        return isSigned ? call(std::int32_t{}) : call(std::uint32_t{});
    default:
        return isSigned ? call(std::int64_t{}) : call(std::uint64_t{});
    }
}

}  // namespace detail

/// Evaluates the instructions and matchers of one image over one Scope.
class Evaluator {
public:
    Evaluator(const SuiteImage &image, Scope &scope, EvalHost &host) : image_(image), scope_(scope), host_(host) {}

    /// The value of `instr`.
    Datum eval(const Instr &instr) {
        switch (instr.op) {
        case Op::Bool:
            return Datum::boolean(instr.flag);
        case Op::Int:
            return number(instr.number.low, instr.cls);
        case Op::Real: {
            Datum out;
            out.kind = Kind::Float;
            out.real = std::stod(instr.text);
            if (instr.cls.bits == 32) {
                out.real = static_cast<double>(static_cast<float>(out.real));
            }
            return out;
        }
        case Op::Text:
            return Datum::string(instr.text);
        case Op::Bytes:
            return Datum::bytes(instr.octets);
        case Op::Null:
            return Datum{};
        case Op::Name:
            return read(instr.text);
        case Op::Field:
            return variable(instr.text);
        case Op::Payload:
            return scope_.payload;
        case Op::Subject:
            return scope_.subject;
        case Op::Parameter:
            return read(instr.text);
        case Op::Member:
            return memberOf(eval(instr.args.at(0)), instr.text);
        case Op::Index:
            return element(eval(instr.args.at(0)), eval(instr.args.at(1)));
        case Op::Utf8: {
            const Datum text = eval(instr.args.at(0));
            return Datum::bytes(std::vector<std::uint8_t>(text.text.begin(), text.text.end()));
        }
        case Op::Unary:
            return unary(instr);
        case Op::Binary:
            return binary(instr);
        case Op::Concat:
            return Datum::string(written(eval(instr.args.at(0))) + written(eval(instr.args.at(1))));
        case Op::Choose:
            return eval(truth(instr.args.at(0)) ? instr.args.at(1) : instr.args.at(2));
        case Op::Otherwise: {
            Datum value = eval(instr.args.at(0));
            return value.isNull() ? eval(instr.args.at(1)) : value;
        }
        case Op::Total:
            return total(instr);
        case Op::Checked:
            return checked(instr);
        case Op::Len: {
            const Datum of = eval(instr.args.at(0));
            const std::size_t length = of.kind == Kind::Text    ? of.text.size()
                                       : of.kind == Kind::Bytes ? of.octets.size()
                                                                : of.items.size();
            return Datum::integer(length, false);
        }
        case Op::Round:
            return rounded(std::round(eval(instr.args.at(0)).real));
        case Op::Floor:
            return rounded(std::floor(eval(instr.args.at(0)).real));
        case Op::Call:
            return call(instr);
        case Op::EmptyList: {
            Datum out;
            out.kind = Kind::List;
            return out;
        }
        case Op::List: {
            Datum out;
            out.kind = Kind::List;
            for (const Instr &each : instr.args) {
                out.items.push_back(eval(each));
            }
            return out;
        }
        case Op::Record: {
            Datum out;
            out.kind = Kind::Record;
            out.names = instr.names;
            for (const Instr &each : instr.args) {
                out.items.push_back(eval(each));
            }
            return out;
        }
        case Op::Variant: {
            Datum out;
            out.kind = Kind::Union;
            out.text = instr.text;
            for (const Instr &each : instr.args) {
                out.items.push_back(eval(each));
            }
            return out;
        }
        case Op::Bounded: {
            Datum value = eval(instr.args.at(0));
            const std::size_t length = value.kind == Kind::Text ? value.text.size() : value.octets.size();
            if (length > instr.count) {
                throw EvalFailure("a value of " + std::to_string(length) + " bytes is past the " +
                                  std::to_string(instr.count) + " it is held to");
            }
            return value;
        }
        case Op::Guarded:
            try {
                return eval(instr.args.at(0));
            } catch (const EvalFailure &) {
                host_.failed(instr.failed);
                return Datum::boolean(false);
            }
        case Op::Apply:
            return apply(instr);
        case Op::Replaced: {
            Datum out = eval(instr.args.at(0));
            if (out.kind != Kind::Bytes || instr.count + instr.octets.size() > out.octets.size()) {
                throw EvalFailure("a replacement past the end of the byte string");
            }
            for (std::size_t i = 0; i < instr.octets.size(); ++i) {
                out.octets[instr.count + i] = instr.octets[i];
            }
            return out;
        }
        }
        throw EvalFailure("an instruction with no meaning");
    }

    /// The value of `instr`, which is a condition.
    bool truth(const Instr &instr) {
        const Datum value = eval(instr);
        if (value.kind != Kind::Bool) {
            throw EvalFailure("a condition that is no truth value");
        }
        return value.flag;
    }

    /// The value the template `name` sends, applied to `arguments`.
    Datum templateValue(const std::string &name, std::vector<Datum> arguments) {
        const Template &found = templateNamed(name);
        if (found.value.empty()) {
            throw EvalFailure("the template '" + name + "' sends no one value");
        }
        const Bound bound(scope_, found, std::move(arguments));
        return eval(found.value.front());
    }

    /// Whether `subject` is matched by the template `name`, applied to
    /// `arguments`.
    bool matchesTemplate(const std::string &name, Datum subject, std::vector<Datum> arguments) {
        const Template &found = templateNamed(name);
        const Bound bound(scope_, found, std::move(arguments));
        const Held held(scope_.subject, std::move(subject));
        return matches(found.matcher);
    }

    /// Whether the subject of the scope is matched by `matcher`.
    bool matches(const Matcher &matcher) {
        switch (matcher.op) {
        case MatcherOp::True:
            return true;
        case MatcherOp::Compare: {
            const Datum at = eval(matcher.operands.at(0));
            const Datum with = eval(matcher.operands.at(1));
            if (matcher.comparison == 0) {
                return detail::same(at, with);
            }
            const int order = compare(at, with);
            return matcher.comparison == 1 ? order >= 0 : order <= 0;
        }
        case MatcherOp::Count: {
            const Datum at = eval(matcher.operands.at(0));
            std::size_t length = at.items.size();
            if (at.kind == Kind::Text) {
                length = matcher.characters ? detail::characters(at.text) : at.text.size();
            } else if (at.kind == Kind::Bytes) {
                length = at.octets.size();
            }
            const std::size_t count = matcher.count;
            return matcher.comparison == 0   ? length == count
                   : matcher.comparison == 1 ? length >= count
                                             : length <= count;
        }
        case MatcherOp::Template: {
            Datum at = eval(matcher.operands.at(0));
            std::vector<Datum> arguments;
            for (std::size_t i = 1; i < matcher.operands.size(); ++i) {
                arguments.push_back(eval(matcher.operands[i]));
            }
            return matchesTemplate(matcher.name, std::move(at), std::move(arguments));
        }
        case MatcherOp::Absent:
            return eval(matcher.operands.at(0)).isNull();
        case MatcherOp::Present:
            return !eval(matcher.operands.at(0)).isNull() && matches(matcher.parts.at(0));
        case MatcherOp::AbsentOr:
            return eval(matcher.operands.at(0)).isNull() || matches(matcher.parts.at(0));
        case MatcherOp::Case: {
            const Datum at = eval(matcher.operands.at(0));
            return at.kind == Kind::Union && at.text == matcher.name &&
                   (matcher.parts.empty() || matches(matcher.parts.front()));
        }
        case MatcherOp::All:
            for (const Matcher &part : matcher.parts) {
                if (!matches(part)) {
                    return false;
                }
            }
            return true;
        case MatcherOp::Any:
            for (const Matcher &part : matcher.parts) {
                if (matches(part)) {
                    return true;
                }
            }
            return false;
        case MatcherOp::Not:
            return !matches(matcher.parts.at(0));
        }
        return false;
    }

    /// `value` as `<log>` and a text joined to it show it.
    static std::string written(const Datum &value) {
        switch (value.kind) {
        case Kind::Null:
            return "null";
        case Kind::Bool:
            return value.flag ? "true" : "false";
        case Kind::Int:
        case Kind::Enum:
            return value.flag ? std::to_string(static_cast<std::int64_t>(value.number)) : std::to_string(value.number);
        case Kind::Float:
            return SCE::Forge::presentText(value.real);
        case Kind::Text:
            return value.text;
        default:
            throw EvalFailure("a value that is not written as a text");
        }
    }

private:
    /// Binds the parameters of a template while it is applied.
    class Bound {
    public:
        Bound(Scope &scope, const Template &applied, std::vector<Datum> arguments)
            : scope_(scope), held_(scope.locals.size()) {
            if (arguments.size() != applied.parameters.size()) {
                throw EvalFailure("the template '" + applied.name + "' applied to other arguments than it takes");
            }
            for (std::size_t i = 0; i < arguments.size(); ++i) {
                scope_.locals.emplace_back(applied.parameters[i].first, std::move(arguments[i]));
            }
        }

        Bound(const Bound &) = delete;
        Bound &operator=(const Bound &) = delete;

        ~Bound() {
            scope_.locals.resize(held_);
        }

    private:
        Scope &scope_;
        std::size_t held_;
    };

    /// Holds a value in a place while one thing is evaluated.
    class Held {
    public:
        Held(Datum &place, Datum value) : place_(place), before_(std::exchange(place, std::move(value))) {}

        Held(const Held &) = delete;
        Held &operator=(const Held &) = delete;

        ~Held() {
            place_ = std::move(before_);
        }

    private:
        Datum &place_;
        Datum before_;
    };

    const Template &templateNamed(const std::string &name) const {
        for (const Template &each : image_.templates) {
            if (each.name == name) {
                return each;
            }
        }
        throw EvalFailure("no template '" + name + "'");
    }

    const Datum &variable(const std::string &name) const {
        const auto found = scope_.variables.find(name);
        if (found == scope_.variables.end()) {
            throw EvalFailure("no variable '" + name + "'");
        }
        return found->second;
    }

    Datum read(const std::string &name) const {
        const Datum *local = scope_.local(name);
        return local != nullptr ? *local : variable(name);
    }

    static Datum number(std::uint64_t bits, Class cls) {
        if (cls.kind == 1 || cls.kind == 2) {
            return Datum::integer(detail::held(bits, cls.bits, cls.kind == 2), cls.kind == 2);
        }
        return Datum::integer(bits, false);
    }

    static Datum memberOf(const Datum &of, const std::string &name) {
        if (of.kind == Kind::Record) {
            const Datum *found = detail::member(of, name);
            if (found != nullptr) {
                return *found;
            }
        } else if (of.kind == Kind::Union) {
            // The record a case holds is the union's `value`; its tag, the case.
            if (name == "value" && !of.items.empty()) {
                return of.items.front();
            }
            if (!of.names.empty() && name == of.names.front()) {
                return Datum::enumerated(of.number, of.flag);
            }
        }
        throw EvalFailure("no member '" + name + "'");
    }

    static Datum element(const Datum &list, const Datum &index) {
        const bool negative = index.flag && static_cast<std::int64_t>(index.number) < 0;
        const std::size_t size = list.kind == Kind::Bytes ? list.octets.size() : list.items.size();
        if (negative || index.number >= size) {
            throw EvalFailure("an index out of range");
        }
        const auto at = static_cast<std::size_t>(index.number);
        if (list.kind == Kind::Bytes) {
            return Datum::integer(list.octets[at], false);
        }
        return list.items[at];
    }

    static Datum rounded(double value) {
        // The bounds of the signed 64-bit integers, each exact as a double.
        if (!(value >= -9223372036854775808.0 && value < 9223372036854775808.0)) {
            throw EvalFailure("a real past the range of an integer");
        }
        return Datum::integer(static_cast<std::uint64_t>(static_cast<std::int64_t>(value)), true);
    }

    static double asReal(const Datum &value) {
        if (value.kind == Kind::Float) {
            return value.real;
        }
        return value.flag ? static_cast<double>(static_cast<std::int64_t>(value.number))
                          : static_cast<double>(value.number);
    }

    /// -1, 0 or 1 as `left` is less than, equal to or greater than `right`.
    static int compare(const Datum &left, const Datum &right) {
        const auto of = [](const auto &a, const auto &b) { return a < b ? -1 : (b < a ? 1 : 0); };
        if (left.kind == Kind::Float || right.kind == Kind::Float) {
            return of(asReal(left), asReal(right));
        }
        if (left.kind == Kind::Text && right.kind == Kind::Text) {
            return of(left.text, right.text);
        }
        if (left.kind == Kind::Bytes && right.kind == Kind::Bytes) {
            return of(left.octets, right.octets);
        }
        if (detail::isNumber(left) && detail::isNumber(right)) {
            const bool leftNegative = left.flag && static_cast<std::int64_t>(left.number) < 0;
            const bool rightNegative = right.flag && static_cast<std::int64_t>(right.number) < 0;
            if (leftNegative != rightNegative) {
                return leftNegative ? -1 : 1;
            }
            return of(left.number, right.number);
        }
        throw EvalFailure("values with no order between them");
    }

    Datum unary(const Instr &instr) {
        const Datum operand = eval(instr.args.at(0));
        switch (instr.code) {
        case 0:  // negate
            if (instr.cls.kind == 3) {
                return real(-asReal(operand), instr.cls.bits);
            }
            return number(std::uint64_t{0} - operand.number, instr.cls);
        case 1:  // plus
            return operand;
        case 2:  // not
            return Datum::boolean(!operand.flag);
        default:  // bit not
            return number(~operand.number, instr.cls);
        }
    }

    static Datum real(double value, std::uint8_t bits) {
        Datum out;
        out.kind = Kind::Float;
        out.real = bits == 32 ? static_cast<double>(static_cast<float>(value)) : value;
        return out;
    }

    Datum binary(const Instr &instr) {
        const std::uint8_t code = instr.code;
        if (code == 11) {  // and
            return Datum::boolean(truth(instr.args.at(0)) && truth(instr.args.at(1)));
        }
        if (code == 12) {  // or
            return Datum::boolean(truth(instr.args.at(0)) || truth(instr.args.at(1)));
        }
        Datum left = converted(eval(instr.args.at(0)), instr.cls);
        Datum right = converted(eval(instr.args.at(1)), instr.cls);
        switch (code) {
        case 5:
            return Datum::boolean(detail::same(left, right));
        case 6:
            return Datum::boolean(!detail::same(left, right));
        case 7:
            return Datum::boolean(compare(left, right) < 0);
        case 8:
            return Datum::boolean(compare(left, right) > 0);
        case 9:
            return Datum::boolean(compare(left, right) <= 0);
        case 10:
            return Datum::boolean(compare(left, right) >= 0);
        default:
            break;
        }
        if (instr.result.kind == 3) {
            const double a = asReal(left);
            const double b = asReal(right);
            switch (code) {
            case 0:
                return real(a + b, instr.result.bits);
            case 1:
                return real(a - b, instr.result.bits);
            case 2:
                return real(a * b, instr.result.bits);
            case 3:
                return real(a / b, instr.result.bits);
            case 4:
                return real(std::fmod(a, b), instr.result.bits);
            default:
                throw EvalFailure("an operator a real has not");
            }
        }
        const Class cls = instr.result;
        const std::uint64_t a = left.number;
        const std::uint64_t b = right.number;
        switch (code) {
        case 0:
            return number(a + b, cls);
        case 1:
            return number(a - b, cls);
        case 2:
            return number(a * b, cls);
        case 3:
        case 4:
            return number(divided(a, b, cls, code == 4), cls);
        case 13:
            return number(a & b, cls);
        case 14:
            return number(a | b, cls);
        case 15:
            return number(a ^ b, cls);
        case 16:
        case 17:
        case 18:
            return number(shifted(a, b, cls, code), cls);
        default:
            throw EvalFailure("an operator with no meaning");
        }
    }

    /// An operand of an operation computed at `cls`.
    static Datum converted(Datum value, Class cls) {
        if (cls.kind == 3) {
            return real(asReal(value), cls.bits);
        }
        if ((cls.kind == 1 || cls.kind == 2) && detail::isNumber(value)) {
            return number(value.number, cls);
        }
        return value;
    }

    static std::uint64_t divided(std::uint64_t a, std::uint64_t b, Class cls, bool remainder) {
        if (b == 0) {
            throw EvalFailure("a division by zero");
        }
        if (cls.kind == 2) {
            const auto left = static_cast<std::int64_t>(a);
            const auto right = static_cast<std::int64_t>(b);
            if (right == -1) {
                return remainder ? 0 : std::uint64_t{0} - a;
            }
            return static_cast<std::uint64_t>(remainder ? left % right : left / right);
        }
        return remainder ? a % b : a / b;
    }

    /// A shift by a count at least 0, reduced to the width
    /// (docs/SCE_FORGE.md section 3.4.1).
    static std::uint64_t shifted(std::uint64_t a, std::uint64_t count, Class cls, std::uint8_t code) {
        const std::uint8_t width = cls.bits == 0 ? 64 : cls.bits;
        const bool past = count >= width;
        const auto places = static_cast<unsigned>(past ? 0 : count);
        if (code == 16) {
            return past ? 0 : a << places;
        }
        if (code == 18) {
            const std::uint64_t pattern = detail::held(a, width, false);
            return past ? 0 : pattern >> places;
        }
        const std::uint64_t extended = detail::held(a, width, cls.kind == 2);
        const bool negative = cls.kind == 2 && static_cast<std::int64_t>(extended) < 0;
        if (past) {
            return negative ? ~std::uint64_t{0} : 0;
        }
        return negative ? ~(~extended >> places) : extended >> places;
    }

    Datum total(const Instr &instr) {
        const std::uint64_t a = eval(instr.args.at(0)).number;
        const std::uint64_t b = instr.args.size() > 1 ? eval(instr.args.at(1)).number : 0;
        const bool isSigned = instr.cls.kind == 2;
        const std::uint8_t code = instr.code;
        const std::uint64_t value = detail::atWidth(instr.cls.bits, isSigned, [&](auto zero) -> std::uint64_t {
            using T = decltype(zero);
            const T left = static_cast<T>(a);
            const T right = static_cast<T>(b);
            T out{};
            namespace W = SCE::Forge::Wrapping;
            namespace S = SCE::Forge::Saturating;
            namespace L = SCE::Forge::Lattice;
            // The numbers of the generator's vocabulary (ring_ops.rs).
            switch (code) {
            case 0:
                out = W::add<T>(left, right);
                break;
            case 1:
                out = W::sub<T>(left, right);
                break;
            case 2:
                out = W::mul<T>(left, right);
                break;
            case 3:
                out = W::neg<T>(left);
                break;
            case 4:
                out = S::add<T>(left, right);
                break;
            case 5:
                out = S::sub<T>(left, right);
                break;
            case 6:
                out = S::mul<T>(left, right);
                break;
            case 7:
                if constexpr (std::is_signed_v<T>) {
                    out = S::neg<T>(left);
                } else {
                    throw EvalFailure("a saturating negation of an unsigned value");
                }
                break;
            case 8:
                out = L::max<T>(left, right);
                break;
            case 9:
                out = L::min<T>(left, right);
                break;
            default:
                throw EvalFailure("a total operation with no meaning");
            }
            return static_cast<std::uint64_t>(out);
        });
        return number(value, instr.cls);
    }

    Datum checked(const Instr &instr) {
        const std::uint8_t code = instr.code;
        if (code == 7) {  // index
            return element(eval(instr.args.at(0)), eval(instr.args.at(1)));
        }
        const Datum first = eval(instr.args.at(0));
        const Datum second = instr.args.size() > 1 ? eval(instr.args.at(1)) : Datum{};
        const bool isSigned = instr.cls.kind == 2;
        const std::uint8_t width = instr.cls.bits;
        if (code >= 8) {  // shl, shr, ushr, by a count at least 0
            if (second.flag && static_cast<std::int64_t>(second.number) < 0) {
                throw EvalFailure("a shift by a negative count");
            }
            const std::uint8_t op = static_cast<std::uint8_t>(16 + (code - 8));
            return number(shifted(first.number, second.number, instr.cls, op), instr.cls);
        }
        SCE::Forge::AlgorithmFailure failure;
        const std::uint64_t value = detail::atWidth(width, isSigned, [&](auto zero) -> std::uint64_t {
            using T = decltype(zero);
            namespace C = SCE::Forge::Checked;
            if (code == 6) {  // narrow, from the value's own type
                return static_cast<std::uint64_t>(first.flag
                                                      ? C::narrow<T>(failure, static_cast<std::int64_t>(first.number))
                                                      : C::narrow<T>(failure, first.number));
            }
            const T left = static_cast<T>(first.number);
            const T right = static_cast<T>(second.number);
            switch (code) {
            case 0:
                return static_cast<std::uint64_t>(C::add<T>(failure, left, right));
            case 1:
                return static_cast<std::uint64_t>(C::sub<T>(failure, left, right));
            case 2:
                return static_cast<std::uint64_t>(C::mul<T>(failure, left, right));
            case 3:
                return static_cast<std::uint64_t>(C::div<T>(failure, left, right));
            case 4:
                return static_cast<std::uint64_t>(C::rem<T>(failure, left, right));
            default:
                return static_cast<std::uint64_t>(C::neg<T>(failure, left));
            }
        });
        if (failure.failed()) {
            throw EvalFailure("an arithmetic operation with no value");
        }
        return number(value, instr.cls);
    }

    Datum call(const Instr &instr) {
        const Instr &callee = instr.args.at(0);
        if (callee.op == Op::Name) {
            if (callee.text == "sceFreshSendId") {
                return Datum::string(host_.freshSendId());
            }
            if (callee.text == "sceIn" && instr.args.size() == 2) {
                return Datum::boolean(host_.in(eval(instr.args[1]).text));
            }
            // An enum crosses to its number and back as the value it is.
            if (instr.args.size() == 2 &&
                (callee.text.rfind("sceToNumber_", 0) == 0 || callee.text.rfind("sceFromNumber_", 0) == 0)) {
                return eval(instr.args[1]);
            }
        }
        throw EvalFailure("a call of no function the image holds");
    }

    Datum apply(const Instr &instr) {
        const Template &found = templateNamed(instr.text);
        std::vector<Datum> arguments;
        for (const Instr &each : instr.args) {
            arguments.push_back(eval(each));
        }
        // One argument more than the template takes is the value matched.
        if (arguments.size() == found.parameters.size() + 1) {
            Datum subject = std::move(arguments.front());
            arguments.erase(arguments.begin());
            return Datum::boolean(matchesTemplate(instr.text, std::move(subject), std::move(arguments)));
        }
        return templateValue(instr.text, std::move(arguments));
    }

    const SuiteImage &image_;
    Scope &scope_;
    EvalHost &host_;
};

}  // namespace SCE::Test::Image

#endif  // SCE_CPP_TEST_IMAGE_EVAL_H
