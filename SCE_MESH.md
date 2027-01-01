# SCE Mesh: Distributed SCXML State Machine Framework

## 1. Vision

### Problem

Distributed systems require state machines that span multiple devices, processes, and networks. Today, developers hand-code state logic on top of communication middleware (Zenoh, SOME/IP, gRPC), resulting in:

- Fragile if/else state management scattered across codebases
- No static checking of cross-device state interactions (topology, event coverage, pattern/transport compatibility)
- Tight coupling between application logic and transport protocols
- Impossible to reason about system-wide behavior from a single artifact

### Solution

SCE Mesh extends the SCXML Core Engine with **location-transparent state machine communication**. The same SCXML source can be deployed across devices, processes, and networks by swapping `deploy.yaml` — subject to the distributed-friendly design principles in §17 (authors who violate them see the analyzer either auto-merge partitions or fail the build in strict mode).

```
SCXML Author sees:           sce-build generates:
  <send target="#motor"/>      Local? → direct call (inlined)
                               Remote? → transport-native API call
                               Same ECU? → shared memory write
                               Different ECU? → SOME/IP, Zenoh, CAN native call
                               Cloud? → gRPC stub call
```

### Core Principle

**SCXML authors write business logic. Platform engineers configure deploy.yaml. Neither needs to know the other's domain.** SCXML declares behavioral intent; deploy.yaml declares platform-specific realization; sce-build generates transport-native code that directly calls each middleware's API. A minimal shared runtime (`sce_mesh_common`: scheduler concepts, MPSC event bridge, and optional dedup/ordering/outbound-buffer primitives — see §10.5/§10.6/§10.10) supplies only what cannot be resolved at build time.

### Design Principle: Build-Time Resolution

SCE's core philosophy is: **resolve at build time what can be resolved at build time.** The AOT engine compiles state machines into switch/case at build time. The expression transpiler compiles ECMAScript expressions into target-language code at build time. Transport dispatch follows the same principle — `deploy.yaml` determines routing at build time, and sce-build generates code that calls transport APIs directly. No vtable-based transport abstraction, no dispatch indirection on the hot path, and transport-native features remain reachable (DDS QoS policies, SOME/IP service model, D-Bus object paths, etc.).

### Positioning

SCE Mesh does not compete with communication middleware — it generates code that calls middleware APIs directly. It sits between SCXML authoring and the transport libraries.

Value SCE Mesh adds on top of existing middleware:

- **Build-time topology and pattern-compatibility validation** — `deploy.yaml` + SCXML are checked together; unsupported pattern/transport combinations fail the build (§8.2)
- **AOT code generation** — transport dispatch compiled to direct native API calls (not interpreted at runtime)
- **Single-source multi-deployment** — one SCXML document, many `deploy.yaml` targets (single-process, multi-host, hybrid edge/cloud), subject to §17
- **Build-time artifacts** — routing tables, event serialization, and transport proxies generated automatically from the two inputs

### Scope and Status

SCE Mesh is a **build-time + minimal-runtime** layer. It is explicitly **not**:

- A continuous state replication layer (no shared mutable datamodel, no synchronous remote reads — §8.1)
- A game-netcode framework (MMO-style `UPROPERTY(Replicated)` / Unity NetCode magic variable sync is an external `sce-game-netcode` concern — §8.1)
- A persistence, area-of-interest, or client-prediction layer (external adapters — see project scope boundaries)

Current realization state (see §8.3 and §13 for authoritative detail):

- **Language coverage**: the generated transports (`TransportRouter`) exist for **C++ only**. Every other codegen backend (Rust, Kotlin, Swift, Go, Python, C11) reaches a Mesh core through its host instead: the build lowers a mesh send or request to a host-served one, and the router the host registers (`sce-rust-mesh`, `sce-kotlin-mesh`, `SceMesh`, or its own) carries it (§9.5 "Backend coverage — two routes, one per backend", §mesh-19). No backend refuses a mesh construct at build time any longer. The Interpreter, which is not a codegen backend, reaches a Mesh core through its host too (docs/adr/0084, D6): a send leaves through the target its host registers under the Mesh scheme (`SendHelper::MESH_TARGET_SCHEME`), a child's through the router its parent's factory answered (`IChildMeshRouter`, §21), and a request, which `sce-codegen lower` keeps as written for a `sce-static` document, is served by the router the host registers with `StateMachine::registerMeshRpcInvoker` (§mesh-19). What a router delivers from its own thread enters the Interpreter as any input from another thread does (ARCHITECTURE.md "Engine Threading"). The per-backend table lives in §9.5 and is derived from `tools/codegen/templates/mesh/<dir>/` rather than restated here. Per-language mesh expansion is evaluated case-by-case, not a parity obligation.
- **Pattern coverage**: `service.fire_forget` is realized end-to-end across local/shm/someip/zenoh_keyexpr; `service.request` / `event.subscribe` / `field.get` are realized over someip and zenoh_keyexpr with wire-level correlation. A transport that does not implement a pattern is rejected at build time, never degraded at runtime (§8.3).
- **Conformance scope**: distributed W3C SCXML conformance is a weak-equivalence claim with explicit deferrals; see §16 and `SCE_MESH_CONFORMANCE_MATRIX.md`.

Claims in the rest of this document are contractual relative to this scope. Sections below add, not retract, from it.

---

## 2. Architecture

### Layer Diagram

```
+-----------------------------------------------------------------+
|                      SCXML Documents                             |
|              (design-time, domain-agnostic)                      |
+-----------------------------------------------------------------+
|                      deploy.yaml                                 |
|        (deployment-time, transport-native configuration)         |
+=================================================================+
|                                                                  |
|   +-------------------------------------------------------+     |
|   |          sce-build (AOT Code Generator)                |     |
|   |                                                        |     |
|   |  +---------------+  +--------------------------------+|     |
|   |  | SM Codegen    |  | Transport Codegen               ||     |
|   |  | (existing)    |  | (NEW — per-transport templates) ||     |
|   |  +---------------+  +--------------------------------+|     |
|   |  +---------------+  +--------------------------------+|     |
|   |  | Forge Codegen |  | Topology Analyzer               ||     |
|   |  | (existing)    |  | (NEW — deploy.yaml → routing)  ||     |
|   |  +---------------+  +--------------------------------+|     |
|   +-------------------------------------------------------+     |
|                            |                                     |
|                    generates                                     |
|                            v                                     |
|   +-------------------------------------------------------+     |
|   |           Generated Code (per device)                  |     |
|   |                                                        |     |
|   |  +----------+  +-----------+  +--------------------+  |     |
|   |  | SM Code  |  | Transport |  | Routing Table      |  |     |
|   |  | (AOT)    |  | Code      |  | (constexpr)        |  |     |
|   |  |          |  | (native   |  |                    |  |     |
|   |  |          |  |  API call)|  |                    |  |     |
|   |  +----------+  +-----------+  +--------------------+  |     |
|   +-------------------------------------------------------+     |
|                            |                                     |
|                      links against                               |
|                            v                                     |
|   +-------------------------------------------------------+     |
|   |           Transport Libraries (user-provided)          |     |
|   |                                                        |     |
|   |  +--------+  +-------+  +-----+  +------+  +------+  |     |
|   |  | Zenoh  |  |vsomeip|  | DDS |  | gRPC |  | SHM  |  |     |
|   |  +--------+  +-------+  +-----+  +------+  +------+  |     |
|   +-------------------------------------------------------+     |
|                                                                  |
|   +-------------------------------------------------------+     |
|   |           sce_mesh_common (minimal shared runtime)     |     |
|   |                                                        |     |
|   |  +------------+  +-------------------+                 |     |
|   |  | IScheduler |  | EventQueueBridge  |                 |     |
|   |  | (concept)  |  | (MPSC queue)      |                 |     |
|   |  +------------+  +-------------------+                 |     |
|   +-------------------------------------------------------+     |
+-----------------------------------------------------------------+
```

### Dependency Rule

- SCXML documents reference no platform code and no transport specifics
- deploy.yaml contains all transport-native configuration (QoS, addresses, protocol settings)
- sce-build reads both and generates code that directly calls transport APIs — no runtime indirection
- Generated transport code links against the user-provided transport library (zenoh-c, vsomeip, etc.)
- `sce_mesh_common` provides only the minimal runtime components that cannot be codegen'd: scheduler concepts (OS-dependent timing) and the MPSC event queue bridge (thread synchronization)
- Cross-transport bridging is handled at codegen time: sce-build generates a bridge function that calls both transport APIs, translating events between wire formats. No runtime bridge abstraction needed

### Relationship to Existing SCE Architecture

SCE Mesh extends the existing codegen pipeline within sce-build, following the same pattern as SCE Forge:

```
sce-build (existing Rust binary)
   |
   +-- SM codegen     (existing — SCXML → state machine code)
   +-- Forge codegen  (existing — sce:kind → transform/codec/... code)
   +-- Mesh codegen   (NEW — SCXML + deploy.yaml → transport-native code)

Runtime libraries:
sce_core           (existing — AOT engine, W3C algorithms)
sce_base           (existing — utilities, logging)
sce_scripting      (existing — Lua/JS engines)
sce_runtime        (existing — interpreter)
sce_mesh_common    (NEW — scheduler concepts, MPSC queue, event bridge)
```

`sce_mesh_common` is a thin runtime library (~500-1000 LOC) providing only what cannot be determined at build time: OS-level scheduling and thread-safe event queue bridging. All transport dispatch, routing, serialization, and QoS configuration are resolved at build time by sce-build.

**Consistency with SCE Forge**: Forge adds kind-specific Jinja2 templates to sce-build. Mesh adds transport-specific Jinja2 templates to sce-build. Both follow the same pattern: domain-specific SCXML extensions → build-time analysis → target-language code generation.

```
tools/codegen/templates/
  forge/
    cpp/codec.h.jinja2            # Forge: kind × language templates
    cpp/transform.h.jinja2
    ...
  mesh/
    cpp/mesh_transport.h.jinja2   # Mesh: unified transport routing template
                                  # Handles all transports via {% elif %} dispatch
                                  # per target.transport (local, shm, someip, zenoh_keyexpr, ...)
```

### Relationship to SCE Forge

SCE Mesh and SCE Forge are orthogonal extensions that compose naturally:

```
SCE Forge  = extends WHAT scxml-core-engine can generate (kinds: codec, transform, procedure, ...)
SCE Mesh   = extends WHERE generated code can execute (transports: SOME/IP, Zenoh, SHM, ...)
```

Key integration points:
- **Forge `codec` kind → External protocol adaptation**: When a mesh target communicates with a non-SCE system that requires a specific binary wire format (CAN DBC frame, legacy sensor protocol), the transport template can optionally call Forge codec `encode()`/`decode()` for protocol-native byte packing. This is an opt-in adapter for external systems, not a general event serialization mechanism (see Section 7.5)
- **Forge `procedure` kind → Mesh remote `<invoke>`**: Procedure state machine classes work unchanged with Mesh's remote invoke codegen (see Section 9)
- **Forge `observer` kind → Mesh routing**: Observer-generated threshold events are routed via generated transport code
- **Shared `sce:` namespace**: Both use `http://sce.dev/ext`, both processed at build time by sce-build (see Section 5)
- **Same codegen pattern**: Forge adds kind-specific Jinja2 templates. Mesh adds transport-specific Jinja2 templates. Both are sce-build extensions

**CMake integration**: Generated transport code links against user-provided transport libraries. `sce_mesh_common` provides only the scheduler concepts and MPSC event queue:

```cmake
option(SCE_ENABLE_MESH "Build sce_mesh_common (scheduler + event bridge)" OFF)

# sce_mesh_common is a thin library (~500-1000 LOC):
#   - Scheduler contracts (TickSchedulingTrait, EventDrivenSchedulingTrait)
#   - MPSC event queue bridge (thread-safe event injection)
# Generated transport code links against:
#   - sce_mesh_common (scheduler)
#   - User-provided transport libraries (zenoh-c, vsomeip, etc.)
```

---

## 3. Three Abstraction Axes

### 3.1 Scheduler — When to Execute

Controls how and when state machines process events. Two fundamentally different scheduling models exist — tick-based batch processing and event-driven immediate dispatch. These are separated into **two distinct compile-time contracts**, consistent with the existing `sce_core` patterns (CRTP + C++17 traits checked by `static_assert`).

#### Why Compile-Time Contracts, Not Virtual Interfaces

The AOT engine's core principle is "zero runtime overhead." Using virtual interfaces for the scheduler would introduce vtable indirect calls on every event dispatch — contradicting this principle. The existing codebase already uses this pattern (`StaticExecutionEngine` via CRTP, `StatePolicyConcepts.h`, `EventQueueConcept.h`), so trait-based separation is the natural choice.

#### Trait Definitions

The contracts are C++17 traits, so they mean the same thing in a consumer's C++17 translation unit and in SCE's C++20 ones (ADR 0059 §3); a template that takes a scheduler checks one with `static_assert(TickSchedulingTrait<S>::value, ...)`.

```cpp
// Tick-based: batch processing at fixed intervals.
// S::Duration; on an S& s: s.tick(), and s.deadline() convertible to S::Duration
template <typename S, typename = void> struct TickSchedulingTrait : std::false_type {};
template <typename S>
struct TickSchedulingTrait<S, std::void_t<typename S::Duration, decltype(std::declval<S &>().tick()),
                                          decltype(std::declval<S &>().deadline())>>
    : std::is_convertible<decltype(std::declval<S &>().deadline()), typename S::Duration> {};

// Event-driven: immediate dispatch on arrival.
// S::Event; on an S& s and an S::Event lvalue event: s.onEvent(event)
template <typename S, typename = void> struct EventDrivenSchedulingTrait : std::false_type {};
template <typename S>
struct EventDrivenSchedulingTrait<
    S, std::void_t<typename S::Event, decltype(std::declval<S &>().onEvent(std::declval<typename S::Event &>()))>>
    : std::true_type {};
```

The scheduler names its own associated types (`S::Duration`, `S::Event`) and reaches its own instances; neither operation takes an instance or event batch as a parameter. Passing batches in would make SCE the owner of the instance roster, and the roster is exactly the thing that differs between a game loop holding thousands of entities and an ECU holding one. Each member is also detected on its own (`HasTickTrait`, `HasDeadlineTrait`, `HasOnEventTrait`), asked through `::value` for `if constexpr` capability detection.

SCE ships the contract, not the scheduler. OS timing primitives (RTOS periodic tasks, epoll, game loop timers) cannot be resolved at build time, and they are also the point where an integrator's existing main loop already lives — so the loop stays in the application and SCE supplies the two halves it drives:

```cpp
// Application-owned loop. Nothing here is generated; the two calls are.
while (running_) {
    router.pump...();   // generated TransportRouter: drain inbound envelopes
    engine.step();      // generated state machine: run one macrostep
}
```

`TransportRouter` is emitted per machine by `mesh_transport.h.jinja2` and exposes the drain entry points; the generated state machine exposes `step()`. A tick scheduler calls both on its period; an event-driven scheduler calls the drain from the transport's own notification callback and `step()` after it. Because the application writes this loop, SCE never has to guess whether it may block, own a thread, or run to completion — the three things a shipped scheduler would have to assume.

The traits above are therefore a **published contract for the integrator's scheduler**, not an interface SCE calls. They exist so an integrator writing generic code over its own scheduler types gets a compile error rather than a runtime surprise when a type is wired into the wrong loop shape. `sce/include/mesh/SchedulerConcepts.h` is header-only and definition-only; no SCE translation unit instantiates it, and `sce_mesh_common` carries the envelope codec rather than any scheduler.

#### Integrator scheduler shapes

These are the shapes the two traits are meant to admit. SCE does not ship any of them — each is written by the integrator against its own OS or engine, because each needs a primitive (an RTOS periodic task, an epoll set, a frame timer) that belongs to the host system rather than to a state machine library.

| Shape | Trait | Behavior | Domain |
|-----------|---------|----------|--------|
| Game loop | `TickSchedulingTrait` | Fixed-rate tick (e.g. 60Hz), batch processing | MMORPG, simulation |
| Real-time | `TickSchedulingTrait` | RTOS periodic task, WCET guarantee, priority inheritance | Automotive ECU |
| Event-driven | `EventDrivenSchedulingTrait` | Process on event arrival (epoll/kqueue) | Cloud, microservices |
| Cooperative | `TickSchedulingTrait` | Single-thread round-robin | Bare-metal MCU, AUTOSAR Runnable |

Trait names take the `-ing` suffix so an integrator's own `GameLoopScheduler` or `EventDrivenScheduler` class name never collides with the predicate it satisfies.

### 3.2 Transport Codegen — How to Deliver

Transport dispatch is resolved at **build time**, not runtime. sce-build reads `deploy.yaml` bindings and generates code that directly calls each transport's native API. There is no `ITransport` runtime interface — a unified **Jinja2 codegen template** dispatches per-target to transport-native code.

#### Transport Groups

Transports are classified into three architectural groups. Each group has its own codegen path because the wire semantics are fundamentally different:

| Group | Examples | Wire Model | Codegen Path |
|-------|----------|-----------|--------------|
| **Byte-stream** | local, shm, someip, zenoh_keyexpr, dds, grpc, kafka, nats, udp | opaque bytes (name + data payload) | Mesh-native wire format (Section 7.5) |
| **Signal-based** | can, lin, flexray | fixed frame + bit-packed signals | Schema-driven from `.dbc`/`.arxml` (Section 7.5) |
| **Field-oriented** | opc_ua, dbus_property | named field + typed value | Pattern-driven (`field.get`/`field.set`, Section 8.1) |

The three groups do **not** share a wire format. They share only the logical `(event_name, data)` model at the SCXML layer. Each group generates a different transport send/receive code path:

- **Byte-stream**: canonical CBOR `MeshEnvelope` (see Section 13 Phase 3.5). `MeshEnvelope.data` carries event payload as bytes.
- **Signal-based**: `.dbc` schema drives bit-packed signal encoding. `event_name` maps to CAN ID via deploy.yaml. `MeshEnvelope.data` is ignored — signals are packed from SCXML `<param>` values through schema-aware codegen.
- **Field-oriented**: event becomes a property get/set. `event_name` maps to node_id/object_path. `data` is marshaled as the protocol's typed value (OPC UA Variant, D-Bus Variant).

**Why three groups, not one**: SCE Mesh's logical model `(name, data)` is universal. The wire format is not — CAN has no name field (frame ID is the routing key), OPC UA has no event concept (only property access). Attempting a single wire format across all groups either constrains byte-stream transports unnecessarily (fixed frame sizes to fit CAN) or loses signal-level type information (opaque bytes over CAN). Each group preserves its native semantics.

Within a group, deploy.yaml-only middleware switching works (e.g., someip ↔ zenoh_keyexpr, both byte-stream). Across groups, build-time pattern inference checks that the transport supports each event's inferred pattern (Section 8.2 Transport Capability Matrix). If unsupported, the build fails with a clear diagnostic.

#### Template Architecture

```
tools/codegen/templates/mesh/
  cpp/
    mesh_transport.h.jinja2      # Unified transport routing template
```

A single template generates `TransportRouter` with per-target send functions. Each target's transport type determines the generated code via `{% elif %}` dispatch:

| Transport | Generated Send Pattern | Field Layout |
|-----------|----------------------|--------------|
| `local` | Direct `engine.processEvent()` call (inlined) | Engine reference (per-target) |
| `shm` | `ShmChannel::send()` | ShmChannel (per-target) |
| `someip` | `vsomeip::application::send()` | vsomeip application + thread (per-target) |
| `zenoh_keyexpr` | `zenoh::Session::put()` | Session (device-shared) |
| `dds` | Template slot (Phase 4) | Per-target |
| `can` | Template slot (Phase 4) | Per-target |

The unified template avoids duplicating common boilerplate (namespace, `TransportRouter` struct, constructor, `route_send()` dispatch) across per-transport files. Transport-specific code lives in clearly marked `{% elif %}` blocks with `NEW TRANSPORT` extension points. Each transport receives the full transport-native configuration from deploy.yaml — no abstraction loss.

#### Generated Code Pattern

For each `<send>` target in an SCXML document, sce-build generates a target-specific send function:

```cpp
// [generated] brake_transport.h
namespace SCE::Generated::brake {

// deploy.yaml: "#motor" → transport: dds, topic: "motor/cmd", qos: { ... }
void send_to_motor(const EventDescriptor& event) {
    // DDS native API — full QoS preserved
    static dds_qos_t* qos = make_motor_qos();  // all 22 DDS QoS policies
    auto payload = serialize_event(event);
    dds_write(motor_writer_, &payload);
}

// deploy.yaml: "#dashboard" → transport: can, address: "can0:0x100"
void send_to_dashboard(const EventDescriptor& event) {
    // CAN native API — frame packing, priority
    struct can_frame frame;
    frame.can_id = 0x100;
    pack_event_to_can(event, frame.data, &frame.can_dlc);
    write(can_socket_, &frame, sizeof(frame));
}

// Routing: compile-time dispatch
void route_send(const char* target, const EventDescriptor& event) {
    // constexpr hash or if-else chain — no vtable, no map lookup
    if (__builtin_strcmp(target, "#motor") == 0) send_to_motor(event);
    else if (__builtin_strcmp(target, "#dashboard") == 0) send_to_dashboard(event);
}

}  // namespace SCE::Generated::brake
```

#### Error Propagation Contract

Transport errors must be surfaced to the SCXML state machine as W3C-compliant `error.communication` events. Each transport template generates error handling code that converts transport-native errors into SCXML events:

```
Protocol error (e.g., SOME/IP TIMEOUT, CAN bus-off, gRPC UNAVAILABLE)
    |
    v
Generated error handler (transport-native):
    DDS:     on_subscription_matched(0)
    vsomeip: availability_handler(NOT_AVAILABLE)
    CAN:     read() returns -1, errno == ENETDOWN
    |
    v
Generated code creates SCXML event:
    name:   "error.communication"        (W3C SCXML 3.12.2)
    data:   { transport: "dds",
              target: "#motor",
              reason: "PEER_LOST",
              original_event: "brake.activate" }
    |
    v
Event enters external event queue of the sending state machine
    |
    v
SCXML <transition event="error.communication"> handles it
```

QoS violation behavior is generated per-transport from deploy.yaml configuration:

| Situation | Generated Behavior |
|-----------|----------|
| Reliable binding send fails | Transport-native retry (DDS: reliability QoS, SOME/IP: method retry), then `error.communication` |
| `<invoke>` deadline exceeded | Timer-based enforcement in generated code, `error.invoke.ID` with `RpcStatus::DeadlineExceeded` |
| Transport disconnected | Transport-native disconnect detection, `error.communication`, instance lifecycle → DRAINING |
| Best-effort binding send fails | Silent drop, no error event (fire-and-forget semantics) |

#### Supported Transports

**Intra-ECU (same device, different processes)**

| Template | Mechanism | Latency | Native Features Preserved |
|----------|-----------|---------|---------------------------|
| `shm_transport` | Ring buffer in shared memory | < 1 us | Zero-copy, lock-free MPSC |
| `dbus_transport` | D-Bus session/system bus | < 100 us | Object paths, interfaces, signals, method calls |

**Vehicle Network (ECU to ECU)**

| Template | Mechanism | Latency | Native Features Preserved |
|----------|-----------|---------|---------------------------|
| `someip_transport` | SOME/IP over Ethernet | < 1 ms | Service model, event groups, SD, method call/fire-and-forget |
| `zenoh_transport` | Zenoh pub/sub + query | < 1 ms | Key expressions, SHM, QoS reliability/congestion, scouting |
| `can_transport` | CAN bus frames | < 1 ms | Frame ID priority, DBC signal packing, CAN FD support |
| `dds_transport` | DDS (Cyclone/Connext) | < 1 ms | **All 22 QoS policies**, typed topics, content filters, partitions |

**Cloud / Game / IoT**

| Template | Mechanism | Latency | Native Features Preserved |
|----------|-----------|---------|---------------------------|
| `grpc_transport` | gRPC stubs | < 10 ms | Unary/streaming RPCs, metadata, interceptors, TLS |
| `zenoh_transport` | Zenoh (reusable) | < 1 ms | Peer/client/router modes, key wildcards |

### 3.3 Discovery — Where to Find

Discovery determines how logical `#target` IDs are resolved to physical addresses. Like transport, discovery follows the build-time-first principle:

**Static Discovery (codegen'd):** deploy.yaml bindings are compiled into `constexpr` routing tables. Zero runtime overhead. This is the primary mode for Phase 1-3.

**Runtime Target Selection (Phase 5):** SCE does not reimplement transport-native service discovery. When a client wants to select among runtime instances of an already-declared binding (cloud auto-scaling, game zone migration), binding value-field placeholders (§14.4) substitute a `<param>` value into the transport's native address at the send site; the transport stack (Zenoh scouting / vsomeip SD) handles peer availability. No SCE-maintained peer table, no `IDiscovery` trait, no `runtime_targets_` map.

```
Phase 1-3: Static (build-time)       — constexpr routing tables
Phase 5:   Runtime target selection  — binding placeholders + transport-native routing
Phase 6:   Multi-session (deferred)  — server-side instance pool
```

#### Static Discovery (Phase 1-3)

deploy.yaml bindings are resolved at build time. Generated code contains compile-time constant routing:

```cpp
// [generated] brake_routing.h — no runtime lookup
namespace SCE::Generated::brake {
constexpr auto route_target(const char* target) {
    if (eq(target, "#motor"))     return &send_to_motor;
    if (eq(target, "#dashboard")) return &send_to_dashboard;
    return &send_error_unknown_target;
}
}
```

#### Runtime Target Selection via Binding Placeholders (Phase 5)

SCE Mesh does not reimplement transport discovery. When a transport has a native routing layer (Zenoh's KeyExpr matching with scouting and gossiping, vsomeip's SD with availability handlers, DDS participant discovery), SCE emits the transport-specific identifier (KeyExpr string or `(service_id, instance_id, method_id)` triple) and hands off to the transport. Peer availability tracking, endpoint resolution, and failover live inside the transport stack.

The one primitive SCE adds above the transport is **binding value-field placeholders**: deploy.yaml binding values may carry `{name}` tokens that are substituted at `<send>` / `<invoke>` time from `<param>` values. This lets a single binding represent a family of runtime targets without SCE maintaining a peer table.

```yaml
# deploy.yaml excerpt
bindings:
  "#player":
    transport: zenoh_keyexpr
    key: "sce/player/{id}"    # {id} resolved at runtime
```

```xml
<!-- SCXML -->
<invoke type="sce:mesh-rpc" src="#player">
  <param name="_mesh_event" expr="'service.request.damage'"/>
  <param name="id" expr="targetPlayerId"/>
</invoke>
```

Codegen emits `zenoh::KeyExpr("sce/player/" + std::to_string(targetPlayerId))` and calls `session.put` or `session.get`. Zenoh's native routing delivers the envelope to whichever peer has declared a matching subscriber; SCE does not enumerate peers.

Transports without a native routing layer (local, shm, custom_tcp, can) do not support placeholder bindings — see §4.3 and §16.8.3. The spec-level capability axes are `TransportDescriptor::pool_shape` (None / Open / Bounded) and `::pool_member_carrier` (None / TypedInstanceId / StringSegment); see §10.4.2.

Cross-transport automatic bridging is explicitly rejected (not deferred) — see §14.5. A machine that receives over one transport and forwards over another does so through explicit SCXML transitions, not middleware-level envelope translation.

---

## 4. Discovery Modes and Conflict Resolution

When multiple transports coexist, their native service discovery mechanisms can conflict. SCE Mesh prevents this through three discovery modes.

### 4.1 Static Mode (Build-Time Resolved)

All bindings are determined at build time. No runtime discovery. Zero ambiguity.

```yaml
# deploy.yaml
topology:
  ecu_a:
    machines:
      brake:
        bindings:
          "#motor":     { transport: someip, address: "service:0x1001" }
          "#dashboard": { transport: can,    address: "can0:0x100" }
```

Generated code contains compile-time constant routing tables. Protocol-native SD is not used.

**Best for**: Deterministic automotive, embedded systems.

### 4.2 Scoped Mode (Domain-Partitioned)

Each protocol owns a URI scheme. No overlap, no competition. **Importantly, URI schemes are declared only in `deploy.yaml`, never in SCXML documents.** SCXML always uses logical `#id` targets to preserve location transparency.

```yaml
# deploy.yaml — URI scopes are a deployment concern, not an authoring concern
discovery:
  mode: scoped
  scopes:
    someip: "ecu://**"       # ECU-to-ECU: SOME/IP only
    dbus:   "proc://**"      # IPC: D-Bus only
    grpc:   "cloud://**"     # Cloud: gRPC only
    zenoh_keyexpr: "robot://**"  # Robotics: Zenoh only

  # Map logical SCXML targets to scoped URIs
  bindings:
    "#motor":     "ecu://motor"
    "#logger":    "proc://logger"
    "#analytics": "cloud://analytics"
```

SCXML remains domain-agnostic:

```xml
<!-- SCXML always uses #id — no protocol knowledge -->
<send target="#motor" .../>      <!-- deploy.yaml maps to ecu://motor -->
<send target="#logger" .../>     <!-- deploy.yaml maps to proc://logger -->
<send target="#analytics" .../>  <!-- deploy.yaml maps to cloud://analytics -->
```

The runtime resolves `#id` -> scoped URI -> protocol-specific discovery at startup. This preserves the Vision's core promise: the same SCXML runs unchanged across domains.

**Best for**: Multi-protocol systems with clear domain boundaries.

### 4.3 Dynamic Mode (Priority-Based Resolution)

Multiple protocols may discover the same instance. SCE Registry is the single authority.

```yaml
discovery:
  mode: dynamic
  resolution:
    strategy: priority
    priority_order:
      - local       # same process: direct call
      - shm         # same machine: shared memory
      - someip      # same network: SOME/IP
      - zenoh_keyexpr  # same network: Zenoh
      - udp         # remote: UDP
      - grpc        # remote: gRPC (fallback)
  dedup:
    key: instance_id
    ttl: 5s
    tiebreak: priority_order
```

**Best for**: Game server auto-scaling, IoT fleet management.

**Phase 5 scope**: only the "transport-native runtime target selection" subset of dynamic mode is landed. Priority-based cross-transport resolution (`resolution.strategy: priority`), per-instance dedup (`dedup.key: instance_id`), external registries (Consul, etcd, mDNS), and an SCE-level peer table are all deferred or rejected. What IS landed is the binding-value-field placeholder mechanism described in §3.3 and formalised in §14.4 — a deploy.yaml binding may carry `{name}` tokens resolved at `<send>` / `<invoke>` time from `<param>` values. Per-transport capability gating is enforced at build time on two orthogonal registry axes (`TransportDescriptor::pool_shape` and `::pool_member_carrier`): today Zenoh supports open placeholder substitution, DDS supports a bounded `members:` list (because a writer built at invoke time has not finished discovery and a VOLATILE writer drops its first sample — see §14.4), SOME/IP supports a bounded `instances:` list (because vsomeip's `request_service(ANY_INSTANCE)` does not actually subscribe to every instance), and custom_tcp / shm / local / can do not support placeholders at all.

### 4.4 Event Deduplication

Event deduplication applies **only when the discovery mode or transport can produce duplicates** (Dynamic mode with failover, multi-path delivery). It is not required for Static or Scoped modes with single-path routing.

**When enabled** (Dynamic mode, or a deploy.yaml binding with reliable QoS + failover):

```
SCE Event Header (optional, added by generated transport code):
  source:     instance_id
  seq:        per-source sequence number (lightweight counter)
```

Receiver drops events where `seq <= last_seen_seq[source]`.

**When disabled** (Static mode, single-path Scoped mode):

No header overhead. Events are delivered as-is, matching the zero-overhead principle for safety-critical and resource-constrained environments.

**Realization status.** The discovery-mode half of the trigger above is unreachable in the current tree: only §4.1 Static mode is built, §4.2 and §4.3 are deferred, and a `discovery:` block in deploy.yaml is rejected outright. So the "Dynamic mode with failover" path this section gates on cannot be entered.

The transport half is built, and not here. A transport that can re-deliver is handled by §10.5 `DedupRouter`, which keys on `(source, envelope id)` rather than adding a counter — the envelope already carries a UUID v7 id, so a separate dedup header would be a second identity for the same message. A transport that can reorder is handled by §10.6 `OrderingBuffer`, whose admit path drops any envelope below the per-source next-expected sequence — the `seq <= last_seen_seq[source]` rule above, reached through the `ordering: required` binding flag instead of through a discovery mode. Both stamps are optional envelope fields, absent when no binding asks for them, which is the zero-overhead property this section requires when disabled.

### 4.5 Instance Lifecycle

Prevents events from being sent to partially-initialized instances:

```
REGISTERED  -> declared in deploy.yaml
DISCOVERED  -> found by at least one protocol
READY       -> state machine initialized, accepting events
ACTIVE      -> normal operation
DRAINING    -> shutting down, rejecting new events
GONE        -> removed
```

Events arriving before READY are buffered (configurable timeout).

**Realization status.** The lifecycle above is a model, not a built state machine: `DISCOVERED` presupposes the §4.2/§4.3 discovery modes this tree does not build, and no runtime component tracks a per-instance `REGISTERED → … → GONE` progression. What *is* built is the half that matters to an author — the buffering, and its timeout. §10.10's `OutboundBuffer` holds outbound envelopes while the peer's transport-native readiness primitive says "not yet", and bounds the hold in both dimensions: `outbound_buffer.max_pending_per_target` caps how many, `outbound_buffer.max_age_ms` caps how long. Both are deploy.yaml fields, and exceeding either raises `error.communication` (§16.7 rows 9 and 15) rather than dropping silently. The sentence above should be read as pointing there.

---

## 5. QoS Model: Deploy-Time Realization

QoS is a **deployment concern**, not a state machine concern. A single SCXML document must be deployable across domains (vehicle ECU with DDS QoS profiles, IntraECU with SHM, MMORPG with UDP + best-effort) without rewriting the state logic. Placing QoS in SCXML couples the machine to a specific deployment, which contradicts SCE Mesh's core principle: **the same SCXML runs in three different domains by swapping deploy.yaml**.

**Decision (Session E1 path B/C, 2026-04-14)**: QoS lives entirely in deploy.yaml. SCXML carries only event names and transitions.

### Rationale

- **Location transparency**: SCXML author writes `<send event="brake.activate" target="#motor"/>`. The QoS policy ("reliable, 1ms deadline, highest priority") is a property of the *deployment*, not the message. Same `<send>` in a test harness may have zero QoS; in production may have full DDS reliability+deadline+history.
- **Single source of truth**: QoS is already native to each transport (DDS QoS policies, SOME/IP protocol selection, Zenoh reliability). Declaring it in SCXML creates a second source that must stay in sync.
- **W3C purity**: No SCXML extensions for QoS means graceful execution in any conforming SCXML 1.0 processor.

### Deprecated: SCXML QoS Attributes

`sce:qos`, `sce:deadline`, `sce:priority` (and related `sce:*` send-time attributes) are **removed in Session E1**. The parser rejects them as hard errors (`validation/removed-attribute`); the full migration map and the authoritative migration timeline (Stage 1 warning retired, Stage 2 hard error is the current state) live in §13 "Session C/D attribute deprecation". See there for authoritative wording.

### deploy.yaml QoS (Realization Layer)

Transport-native QoS configuration with full feature access:

```yaml
topology:
  brake_ecu:
    machines:
      brake:
        bindings:
          "#motor":
            transport: dds
            topic: "vehicle/powertrain/motor/cmd"
            qos:
              # Full DDS QoS — all 22 policies available
              reliability: RELIABLE
              durability: TRANSIENT_LOCAL
              deadline: 10ms
              liveliness: AUTOMATIC
              lease_duration: 1s
              history:
                kind: KEEP_LAST
                depth: 5
              resource_limits:
                max_samples: 100
                max_instances: 1
              transport_priority: 7

          "#dashboard":
            transport: someip
            service: 0x1001
            instance: 0x01
            # Full SOME/IP settings — service model preserved
            protocol: TCP          # TCP for reliable, UDP for fire-and-forget
            serializer: someip
            event_group: 0x01
```

sce-build reads the native QoS and generates code that passes these values directly to the transport API:

```cpp
// [generated] — DDS QoS applied natively, not mapped through abstraction
static dds_qos_t* make_motor_qos() {
    auto* q = dds_create_qos();
    dds_qset_reliability(q, DDS_RELIABILITY_RELIABLE, DDS_MSECS(100));
    dds_qset_durability(q, DDS_DURABILITY_TRANSIENT_LOCAL);
    dds_qset_deadline(q, DDS_MSECS(10));
    dds_qset_liveliness(q, DDS_LIVELINESS_AUTOMATIC, DDS_SECS(1));
    dds_qset_history(q, DDS_HISTORY_KEEP_LAST, 5);
    dds_qset_resource_limits(q, 100, 1, DDS_LENGTH_UNLIMITED);
    dds_qset_transport_priority(q, 7);
    return q;
}
```

### Mesh-core delivery settings

A few per-binding settings are not the transport's but the Mesh core's, which realises them above any transport: `codec:`, `ordering:` (§10.6) and `receipt:` (§10.11). They sit on the binding beside `transport:`, not under `qos:`, and they are deployment choices for the same reason transport QoS is. `receipt:` chooses between the receipt a transport reports, with a loss across a restore reported as `error.communication` (the default), and durable receipt, where nothing the receiver was sent is lost across a crash; deadline-bound and loss-tolerant traffic keeps the first, traffic with no recovery of its own takes the second (ADR 0045; not parsed yet, §10.11 "Status"). `delivery: causal` makes a binding a causal broadcast group that names its group and initial view under `group:`: each envelope carries its author's dot and causal context, the receiver delivers every change once and only after every change it depends on, gaps are repaired by exchanging vectors and never skipped, `ordering:` is refused beside it and the dedup window is not applied to it (§10.12; ADR 0085 sections 3.2 and 3.3). Every backend that generates Mesh code carries it: the Rust, Kotlin and Swift cores on the transports their peer tables name, and the generated C++ router on every transport it serves (`local`, `shm`, `someip`, `zenoh_keyexpr`, `custom_tcp`, `dds`).

### Build-Time Validation

With QoS in deploy.yaml only, validation is a one-sided check: each binding's transport-native QoS must be valid for that transport (e.g., a DDS binding must have valid DDS policies). sce-build catches typos via `deny_unknown_fields` on the per-transport config structs.

Cross-transport policy consistency (e.g., "all brake-critical events across DDS and SOME/IP must be reliable") is expressed via deploy.yaml `pattern_defaults` or binding group labels — not via SCXML hints.

### `sce:` Namespace Scope

SCE Mesh introduces **exactly one** SCXML extension: `<invoke type="sce:mesh-rpc">` (spec in §9.5; wire encoding in §13 MeshEnvelope schema). This is a type *value*, not a new attribute, and W3C SCXML §6.4 explicitly reserves invoke `type` as implementation-defined.

SCE Forge continues to use `sce:` attributes for its codegen (`sce:kind`, `sce:type`, `sce:service`, etc.). See SCE_FORGE.md §3.6. SCE Mesh does not introduce any attributes in the `sce:` namespace.

### Future Direction: Distributed Transaction Patterns

The following patterns address distributed consistency but are **out of scope for the initial specification**. They may be defined in a separate extension specification after Phase 1-3 are validated:

- **Saga pattern** (`sce:saga`, `sce:compensate`) — orchestrated compensation transactions
- **Consistency modes** (`sce:consistency="strong|eventual"`) — cross-instance consistency guarantees

These are orchestration-layer concerns, not state machine concerns. Mixing them into the SCXML namespace risks violating W3C compatibility and the core simplicity of the state machine model. If needed, they should be implemented as a higher-level orchestration layer that uses SCE Mesh as its execution substrate.

---

## 6. Build Profiles

A Build Profile is a deploy.yaml configuration that selects a Scheduler type and declares transport bindings. sce-build reads the profile and generates all transport-specific code. The scheduler remains a runtime concept (OS-dependent timing); transport dispatch is fully codegen'd.

### 6.1 Vehicle Profile

```yaml
# deploy.yaml
profile: vehicle
scheduler:
  type: real_time
  cycle_ms: 1

topology:
  brake_ecu:
    platform: qnx
    target: aarch64
    machines:
      brake:
        bindings:
          "#motor":     { transport: someip, service: 0x1001, instance: 0x01 }
          "#dashboard": { transport: can, address: "can0:0x100" }

discovery:
  mode: static

qos:
  defaults:
    qos: reliable
    deadline: 10ms
```

Generated application code:

```cpp
int main() {
    // Scheduler is the only runtime component — OS-dependent timing
    SCE::Mesh::RealTimeScheduler scheduler{.cycle_ms = 1};

    // Transport init is generated — calls vsomeip/SocketCAN APIs directly
    SCE::Generated::brake::init_transports();

    // SM + routing are generated — no runtime abstraction
    SCE::Generated::brake::BrakeSM sm;
    scheduler.run([&](auto events) {
        sm.processEvents(events);
    });
}
```

### 6.2 IntraECU Profile

```yaml
profile: intra_ecu
scheduler:
  type: event_driven

topology:
  this_machine:
    machines:
      brake:
        bindings:
          "#motor": { transport: shm, address: "/sce_motor", size: "4MB" }

discovery:
  mode: static
```

### 6.3 DDS Profile (Full QoS)

```yaml
profile: dds_vehicle
scheduler:
  type: real_time
  cycle_ms: 5

topology:
  brake_ecu:
    machines:
      brake:
        bindings:
          "#motor":
            transport: dds
            topic: "vehicle/powertrain/motor/cmd"
            domain: 0
            qos:
              reliability: RELIABLE
              durability: TRANSIENT_LOCAL
              deadline: 10ms
              liveliness: AUTOMATIC
              lease_duration: 1s
              history: { kind: KEEP_LAST, depth: 5 }
              resource_limits: { max_samples: 100 }
              transport_priority: 7
              # All 22 DDS QoS policies available here

discovery:
  mode: static
```

sce-build generates code that calls `dds_create_qos()` with every specified policy — no feature loss.

### 6.4 Custom Transport

To add a new transport, work through every step below (§10.4.2 defines the registry entry; this section is the single step-by-step list — code comments point here rather than restating it):

1. **`mesh::transport` registry entry** — add one `TransportDescriptor` static, list it in `lookup()`, and add its name to `implemented_names()` and `known_names()`. The descriptor declares the codegen shape, the supported communication patterns (§8.2), whether a template exists, the required and optional deploy.yaml binding fields, and the capability flags §10.4.2 tabulates. An unknown transport name yields no descriptor, and codegen rejects it (`CodegenError::UnsupportedTransport`); a descriptor with `implemented: false` is rejected at the Rust stage rather than deferred to a C++ `#error`.

2. **Typed topology state** — add a `TransportState` variant and its `transport_name()` arm in `mesh/topology.rs`, and build it in `build_transport_state`. Also review the transport-name string literals across `mesh/deploy.rs`, `mesh/topology.rs`, `mesh/codegen.rs` and `lib.rs`: a list that means "every connection-oriented transport" or "every implemented transport" must learn the new name.

3. **Device-shared session config** (only when the transport has one, like Zenoh) — add a typed struct field to `deploy::TransportConfigs`. `serde` + `deny_unknown_fields` then reject invalid values at parse time.

4. **Codegen inputs** — add a context struct in `mesh/codegen.rs`, a field on `MeshCodegenInputs`, and thread it through `compile_mesh_transport` in `lib.rs`, pre-escaping for C++ via `cpp_string_literal()` before inserting into the template context.

5. **`mesh_transport.h.jinja2` `{% elif %}` blocks** — the `NEW TRANSPORT` extension points are the minimum:
   - (A) Includes
   - (B) Per-target constants
   - (C) Per-target send functions
   - (D1-D5) TransportRouter fields, constructor, init/shutdown, route_send

   An implemented transport is also branched in the server arms, subscribe, the server response deadline (§9.5.1), liveness and the scxml-invoke paths. Search the template for an existing transport of the same shape to find each branch.

6. **Runtime** — the transport's runtime header under `sce/include/mesh/transports/` (or the vendor library the generated code calls directly), its CMake link, and a mesh fixture in `tests/CMakeLists.txt`.

7. **Registry-derived checks** — add the transport's row to the §8.2 matrix and its name to the `ORDER` list of `spec_matrix_matches_the_registry`, and its binding keys to `every_known_binding_field_has_a_reader`.

8. **Fault mapping** — map the transport's disconnect signal onto the §16.7 liveness row, and every native error onto a §16.7 catalogue reason (the catalogue is closed).

Because shape and capabilities live in one descriptor rather than two parallel functions, they cannot drift apart; the template's `#error` fallback catches a missing step 5 arm at C++ compile time.

```
// Unknown transport in Rust pipeline:
// "transport 'my_transport' has no C++ template arm (target '#motor')"
//
// Unknown transport in generated C++ code:
// #error "SCE Mesh: unsupported transport 'my_transport' for target '#motor'..."
```

---

## 7. Build Pipeline

### 7.1 Inputs

```
project/
  scxml/
    brake.scxml           # state machine definitions
    motor.scxml
    dashboard.scxml
  deploy.yaml             # topology + transport bindings
  events.yaml             # event payload type definitions (buffer-based transports)
  vehicle.dbc             # CAN signal definitions (signal-based transports, optional)
```

### 7.2 Build Tool Analysis

```
sce-codegen generate scxml/*.scxml --deploy deploy.yaml -o generated/

Step 1: Parse all SCXML documents
  brake.scxml   -> name="brake"
  motor.scxml   -> name="motor"
  dashboard.scxml -> name="dashboard"

Step 2: Build topology map
  brake  --send--> motor       ("motor.cut_power", "motor.resume")
  brake  --send--> dashboard   ("brake.indicator.on/off")
  motor  --send--> dashboard   ("motor.status.*")

Step 3: Apply deployment map (deploy.yaml)
  device_a: [brake]
  device_b: [motor]
  device_c: [dashboard]

Step 4: Boundary analysis
  brake->motor:     cross-device -> generate transport-native send code
  brake->dashboard: cross-device -> generate transport-native send code
  (same-device targets: generate direct call, inlined away)

Step 5: Select codegen template per transport
  brake->motor (someip):    someip_transport.h.jinja2
  brake->dashboard (can):   can_transport.h.jinja2

Step 6: Generate per-device artifacts (SM + transport + serialization)

Step 7: Build-time validation
  - All <send> targets resolve in deploy.yaml
  - All deploy.yaml named entities (service/method/event_group) resolve in external infra config (vsomeip.json / zenoh.json5)
  - Every inferred request↔response pair is complete on both sender and receiver
  - Event coverage: every sent event has at least one receiver
```

### 7.3 Outputs

```
generated/
  device_a/
    brake_sm.h              # AOT state machine (existing codegen)
    brake_transport.h       # transport-native send/subscribe (generated from templates)
    brake_events.h          # event serialization/deserialization
    brake_mesh_main.h       # transport init + scheduler wiring

  device_b/
    motor_sm.h
    motor_transport.h
    motor_events.h
    motor_mesh_main.h

  device_c/
    dashboard_sm.h
    dashboard_transport.h
    dashboard_events.h
    dashboard_mesh_main.h
```

One `generate` run with the deploy writes a machine and its transport together: they are made from
the same model, after the deploy's mutations, and are one generation's outputs. A build declares
them from that run's plan (`sce-codegen --plan generate ... --deploy`, `sce_codegen_generation` in
`cmake/SCECodegenPlan.cmake`), so each file has the one command that writes it as its producer, and
the run's depfile names what it read: the document, the deploy, the sibling documents of its source
set, the templates, and each external configuration the deploy names (a device's `vsomeip.json`).
`--transport-only` writes the transport without the machine, for a peer table committed on its own
whose machine is built elsewhere; a build that generates the machine as well does not split the
generation, since the machine run with the deploy writes the transport too.

A deployment whose machines import other documents is generated as one set:
`sce-codegen orchestrate --scxml a.scxml --scxml b.scxml --with-imports --deploy deploy.yaml -o generated/`
compiles the documents named and every document they reach, and gives each statechart of the set
what `generate --deploy` gives one document, by the same library steps (`sce_build::compile_set`):
the deploy's mutations before its machine is generated, then its transport beside the machine, the
same transport `generate --deploy` writes for that machine. The run's manifest lists every machine's
transport, its depfile names what each transport read, and it prints each machine's notices, then
every event a machine of the set sends that the machine it names takes in no transition (the event
coverage of step 7, which needs every model at once). Every transport file is named by its machine;
a file two documents of the set would both write is refused, naming both. A statechart the run names
is a machine of the deployment, so one the deployment places no machine on is refused, as
`generate --deploy` refuses it; a statechart the set only reached through `--with-imports` is a
member, placed when the deployment places it and otherwise generated as written, with no transport
and no refusal. `generate --deploy` refuses `--with-imports`, since a deployment is a set's
question, and a set is generated for no one partition: a partition's machine is
`generate --partition`'s.

### 7.4 Generated Transport Code

Each target binding generates a dedicated send function that calls the transport API directly:

```cpp
// [generated] brake_transport.h
namespace SCE::Generated::brake {

// Generated from someip_transport.h.jinja2
// deploy.yaml: "#motor" → { transport: someip, service: 0x1001, ... }
void send_to_motor(const EventDescriptor& event) {
    auto msg = vsomeip::runtime::get()->create_request(/*reliable=*/true);
    msg->set_service(0x1001);
    msg->set_instance(0x01);
    msg->set_method(0x01);
    msg->set_payload(serialize_event(event));
    app_->send(msg);
}

// Generated from can_transport.h.jinja2
// deploy.yaml: "#dashboard" → { transport: can, address: "can0:0x100" }
void send_to_dashboard(const EventDescriptor& event) {
    struct can_frame frame;
    frame.can_id = 0x100;
    pack_event_to_can(event, frame.data, &frame.can_dlc);
    write(can_socket_, &frame, sizeof(frame));
}

// Compile-time routing — no map lookup, no vtable
void route_send(const char* target, const EventDescriptor& event) {
    if (eq(target, "#motor"))     return send_to_motor(event);
    if (eq(target, "#dashboard")) return send_to_dashboard(event);
}

}  // namespace SCE::Generated::brake
```

### 7.5 Generated Event Serialization

Event serialization has two distinct layers with different purposes:

1. **Mesh-native serialization (SCE ↔ SCE)**: Automatic, schema-free. The mesh transport carries SCXML event data as-is between SCE-generated state machines. Both sides run SCE-generated code, so the wire format is an internal concern — no user-defined schema required.
2. **External protocol adaptation (SCE → non-SCE)**: Opt-in, schema-required. When a mesh target is a non-SCE system with a fixed binary protocol (CAN ECU, legacy sensor), a Forge codec or signal database provides the wire format translation.

#### Mesh-Native Serialization (Default, Byte-Stream Group)

For SCE-to-SCE communication over byte-stream transports, the transport carries event data inside a `MeshEnvelope` (see Section 13 Phase 3.5). The SCXML runtime assembles `<param>`, `<content>`, and `namelist` data into a JSON string (via `EventDataHelper::buildJsonFromParams`). The generated `TransportRouter::wireTo()` lambda packs this into a `MeshEnvelope` with UUID v7, source machine name, pattern kind, and payload codec tag, then routes through the target transport.

##### Canonical CBOR Wire Format

All byte-stream transports share a single canonical wire format: **CBOR-encoded `MeshEnvelope`** (RFC 8949 §4.2.1 canonical, integer-keyed map). The schema and key map are pinned in Section 13 Phase 3.5.

The shared codec is `SCE::Mesh::encodeEnvelope()` / `SCE::Mesh::decodeEnvelope()` in `sce/include/mesh/MeshEnvelopeCodec.h`. For SHM, encode/decode are internal to `ShmChannel` (symmetric API: `send(MeshEnvelope)` / `drain()`). For SOME/IP and Zenoh, the generated `send_to_X()` functions call `encodeEnvelope()` directly.

Pattern-based dispatch is handled by `SCE::Mesh::dispatchEnvelope<Policy>()` in `sce/include/mesh/MeshDispatch.h` — single source of truth for envelope-to-engine event delivery, used by `ShmChannel::drain()`, `TransportRouter::onIncoming()`, and `route_send()` local branch.

##### SHM Wire Layout (Control Ring + Payload Arena)

Shared memory has a unique constraint: the lock-free control ring (the forge runtime's SCQ queue, which carries slot indices and no pointers, so it means the same in every process that maps it) requires fixed-size slots, but SCXML events are variable-length. SCE Mesh resolves this through a **control-plus-arena** layout — the textbook approach used by high-performance shm IPC systems (iceoryx, DDS implementations):

```
┌─────────────────────────────────────────┐
│ POSIX shm segment                        │
├─────────────────────────────────────────┤
│ Layout header:                          │
│   ready_magic (atomic uint64)            │ ← startup handshake
├─────────────────────────────────────────┤
│ Control ring buffer (SCQ)                │
│   fixed-size slots: {offset, length}    │ ← 8 bytes each, lock-free
│   capacity: power of 2                  │
├─────────────────────────────────────────┤
│ Payload arena (circular byte buffer)    │
│   variable-size [name\0data] entries    │ ← producer advances head
│   configurable size (default 64KB)      │   consumer advances tail
└─────────────────────────────────────────┘
```

**Producer path**:
1. Reserve `sizeof(cbor_bytes)` in the arena via CAS on head cursor.
2. Write `encodeEnvelope(env)` output to reserved arena region.
3. Push `{arena_offset, length}` to the control ring.

**Consumer path**:
1. Pop `{offset, length}` from the control ring.
2. Read wire bytes from arena at `offset`.
3. Advance arena tail cursor after the entry is consumed.

**Failure modes**:
- Control ring full → `send()` returns false (current behavior preserved).
- Arena has insufficient contiguous space → `send()` returns false. Producer treats identically to ring-full.
- Reader lags → arena fills up → producer back-pressure. No silent truncation.

**Configuration** (deploy.yaml, per-binding):
```yaml
"#motor":
    transport: shm
    shm_arena_bytes: 65536   # default; override for high-throughput bindings
    shm_ring_capacity: 256   # default; must be power of 2
```

This layout eliminates the two shortcomings of fixed-slot shm:
- No waste on small events (name-only events cost ~name_length bytes in arena, 8 bytes in ring).
- No silent truncation on large events (up to `arena_bytes` is accepted).

##### Receive Path Semantics (W3C-Compliant)

The drain-to-engine path must respect W3C SCXML macrostep semantics. Specifically, the mesh transport layer **does not drive macrostep execution** — the application or scheduler owns `step()` timing:

```
Mesh receive flow:
  transport wire → decodeEnvelope → MeshEnvelope
                                         ↓
  dispatchEnvelope<Policy>(env, engine)  ← switch on PatternKind
                                         ↓
  engine.raiseExternal(event, data)      ← enqueues to external queue only
                                         ↓
  (scheduler or application calls step() at its chosen boundary)
                                         ↓
  processEventQueues() → EventMetadataHelper → _event.data in Lua/JS
```

**Responsibilities**:
- **Transport drain**: calls `raiseExternal` for each received event, then returns. No `step()`.
- **Scheduler** (Section 3.1 `TickSchedulingTrait` / `EventDrivenSchedulingTrait`): decides when macrosteps run.
- **Application**: owns the event loop if not using a scheduler.

**Why this separation matters** (W3C SCXML 3.12):
External events are processed in the "next stable configuration" — i.e., between macrosteps, not during one. If the transport layer called `step()` per event, it would force micro-level macrosteps, breaking batch processing semantics and contradicting the Scheduler abstraction. It would also make event ordering dependent on transport arrival order rather than scheduler policy.

The transport layer's job ends at the external queue. The engine's step/tick boundary is a scheduler concern.

##### End-to-End Verification

Each buffer-based transport's runtime test must verify:
1. SCXML with `<param>` on the sender → event data reaches `_event.data` on the receiver's Lua/JS engine.
2. Empty `<param>` case — payload-less events work without overhead.
3. Payload size near arena boundary (shm only) — back-pressure, not truncation.

These scenarios close the gap between "wire format defined" and "data reaches application logic."

##### Summary

```
Byte-stream wire format:
  [event_name\0data_bytes]    — single canonical format, all transports

SHM layout:
  control ring (fixed slots) + payload arena (variable bytes)

Receive path:
  transport drain → raiseExternal → scheduler-owned step → _event.data

Compact binary encoding (future):
  MessagePack/CBOR for data portion — transparent to SCXML/deploy.yaml
```

No `events.yaml`, no codec SCXML, no external schema. The JSON payload from the SCXML runtime is the data. This is sufficient for the majority of mesh use cases where both ends are SCE-generated machines.

#### External Protocol Adaptation (Opt-In)

When a mesh target is a non-SCE system that requires a specific binary wire format, two opt-in mechanisms provide protocol adaptation:

**Forge codec** — for custom binary protocols:

When deploy.yaml specifies a `wire_codec` on a binding, the transport template generates code that calls the Forge-generated codec's `encode()`/`decode()` instead of passing JSON:

```yaml
# deploy.yaml — opt-in codec for external system communication
"#legacy_sensor":
    transport: someip
    service_id: "0x1234"
    wire_codec: sensor_frame    # Forge codec SCXML name — external protocol
```

```cpp
// [generated] — codec adapts SCE event data to external binary format
void send_to_legacy_sensor(const MeshEnvelope& env) {
    std::string json_data(env.data.begin(), env.data.end());
    auto frame = SensorFrameCodec::from_json(json_data);  // JSON → typed struct
    auto bytes = frame.encode();                           // struct → wire bytes
    vsomeip_send(sensor_service_, bytes.data(), bytes.size());
}
```

This is explicitly for interfacing with systems that do not run SCE-generated code and require a specific byte layout. Forge codec remains a protocol-native binary serialization tool — it is not a general event serialization mechanism.

**Signal database** — for automotive signal-based protocols (CAN, LIN):

```yaml
# deploy.yaml — DBC signal import for CAN target
"#motor_ecu":
    transport: can
    address: "can0:0x100"
    signals: "vehicle.dbc"     # DBC file provides bit-level signal layout
```

Types, scaling, offsets, and bit layouts are imported from standard automotive database files (`.dbc`, `.arxml`). The transport template generates bit-packing code from the signal definition:

```cpp
// [generated] brake_can_signals.h — layout derived from vehicle.dbc
namespace SCE::Generated::brake::signals {

struct MotorCutPower {
    static constexpr auto NAME = "motor.cut_power";
    static constexpr uint32_t CAN_ID = 0x100;
    static constexpr uint8_t START_BIT = 0;
    static constexpr uint8_t LENGTH = 16;
    static constexpr float SCALE = 0.1f;
    static constexpr float OFFSET = 0.0f;

    void pack(uint8_t frame[8]) const;
    static MotorCutPower unpack(const uint8_t frame[8]);
};

}  // namespace SCE::Generated::brake::signals
```

#### Summary

```
SCE ↔ SCE communication:   mesh-native (JSON, automatic, no schema)
SCE → external system:      wire_codec (Forge codec, opt-in per binding)
SCE → CAN/LIN:              signal database (.dbc/.arxml, opt-in per binding)
```

SCXML documents never reference serialization details. The choice between mesh-native and protocol adaptation is a deploy.yaml concern — consistent with the core principle that SCXML authors write business logic and platform engineers configure deployment.

### 7.6 What Developers Write

```cpp
#include "generated/brake_sm.h"           // existing AOT state machine
#include "generated/brake_transport.h"    // generated transport code (native API calls)
#include "generated/brake_mesh_main.h"    // generated init + scheduler wiring

int main() {
    // Scheduler is the only runtime component — OS timing is not codegen-able
    SCE::Mesh::RealTimeScheduler scheduler{.cycle_ms = 1};

    // Transport initialization is generated — calls vsomeip/SocketCAN/etc. directly
    SCE::Generated::brake::init_transports();

    // SM is generated (existing), routing is generated (new)
    SCE::Generated::brake::BrakeSM sm;
    scheduler.run([&](auto events) {
        sm.processEvents(events);
    });
}
```

No `TransportSet`, no `StaticRegistry`, no `make_runtime()`. The generated code handles transport initialization, routing, serialization, and error propagation. The developer only provides the scheduler and wires the SM.

### 7.7 Build-Time Verification

The build tool performs conservative static analysis across all SCXML documents. Since distributed state machine verification is generally undecidable (data-dependent conditional sends make exact analysis impossible), all checks use **over-approximation** — they may report false positives but will not miss real issues.

A `<send>` counts wherever the document's executable content holds it, in a branch of an `<if>` and in the body of a `<foreach>` as at the top of a transition: one the machine makes on a condition needs its target's binding, a receiver for its event and a transport that carries its pattern as one it always makes does, and the generated wiring carries it. So does an answer a server raises (`service.response.X`, `field.notify.X`), by which the build knows the machine as the server of `X`.

| Check | Description | Precision | Phase |
|-------|-------------|-----------|-------|
| Topology completeness | All `<send>` targets resolve in deploy.yaml | Exact | 2 |
| Event coverage | Every sent event has at least one receiver | Exact — name matching only | 2 |
| Interface match | Sender event names match receiver transition triggers | Exact — name matching only | 2 |
| Cross-transport ordering | Structurally prevented, not checked — see below | n/a | — |
| Pattern capability | SCXML communication pattern is supported by bound transport (see 8.2) | Exact | 3 |
| Reachability | Every declared state is reachable via some event path | Exact for unconditional, conservative for guarded | 5 |
| Circular dependency detection | Detect potential circular wait in cross-machine `<invoke>` rings | Conservative — may flag safe cycles | 5 |
| Event schema agreement | The sender's and receiver's EventSchemas of each cross-machine `<send>` are revisions of one schema (`mesh/event-schema-mismatch`) | Exact | — |

**Cross-transport ordering** was specified as a warning and is instead ruled out by the schema: `bindings:` is keyed by target and each entry names exactly one `transport:`, with per-event configuration limited to method identity. Two events addressed to the same target therefore cannot take different transports, so there is no state for a check to report. A warning here would be unreachable code.

**Circular dependency detection** takes `<invoke>` edges only. A `<send>` is fire-and-forget, so a mutual send pair — the ordinary request/response topology — carries no wait, and treating it as an edge would make the check noise rather than signal. `<invoke>` is the construct that blocks: the invoking state stays active until the child answers, so a ring of invokes is a ring of waits. Targets named by `srcexpr` or by a hybrid invoke are skipped, because a datamodel expression evaluated at invoke time cannot be resolved at build time. Each ring is reported once per build, by its lexicographically smallest member, since every machine in a deployment is compiled and the ring is visible from all of them.

**How the document of another machine is read.** Some checks read the document of a machine other than the one being built: event coverage reads each receiver's, the circular dependency walk each machine an `<invoke>` reaches, a machine that follows journals (`follows:`, docs/adr/0114) the document of each machine it follows, for the facts it says and the pages it may read of them, the partition rules and the distributability analysis (§14, §16.3) the document of each machine a partition lists, and the build of a machine every other machine's document, for an `<invoke>` that names it remotely (`src="#<machine>"`, §9.6.2) or by its file (§9.6). An `<invoke>` is read off the document's model, so one a fragment holds counts and one a selection of features removes does not; a machine whose document is not there yet (one a later run writes) invokes nothing, and one the standard library does not hold is refused, since no run writes it. Each is read as the run reads its own documents, never as bare text: by its path (`source:` resolved against the deploy file's directory, or a statechart of the standard library, `sce:std/...`, read from the generator that embeds it), so its `<sce:import>`s resolve from its own directory and its `<xi:include>` and `<sce:use>` fragments from there and through the run's `--include-dir`s, in the variant the run's `--features` denote when it is written against a feature model (docs/adr/0057, section 6). A run over a document set (`orchestrate --deploy`) reads a machine of the set as the set compiled it, in that variant, without parsing it again. A document that cannot be read is refused as `mesh/topology-receiver-source-read`, and one its parse refuses as `mesh/topology-receiver-source-parse`, each naming the machine and the path, the second with the refusal the parse gives.

**Event schema agreement across builds.** The devices of one deployment do not all run one build: while it is upgraded, some run the build before a field was added to an event's schema and some the build after (docs/SCE_ACCEPTED_SUBSET.md, "An event schema that grows"). So a sender and a receiver are held to being two REVISIONS OF ONE SCHEMA, not to one schema (docs/adr/0044, `forge::schema_revision::divergence`):

- every field both declare is declared alike — the same type, bound, quantity, `sce:since` and `sce:default`;
- every field only one declares was added after the other's revision: its `sce:since` is past the other's `sce:revision` (a field of the first revision counts as revision 1);
- for each enum field both declare, the enum documents each side's schema imports for it — an enum is its document, as everywhere else, never the alias a machine reads it by — are revisions of one enum by the same rule over variants: one carrier and one openness, every variant both declare with one value and one `sce:since`, every variant only one declares added after the other's revision (`forge::schema_revision::enum_divergence`).

Anything else is `mesh/event-schema-mismatch`, whose message names the field (and, for an enum, the variant) and both revisions: a field re-typed, removed or renamed, two schemas of one revision that declare different fields, two builds that disagree about which revision added a field or what its default is, and a variant removed, renamed or re-valued. A schema on one side only is refused as before; no reason carries an `actual`, since the record is located in the deploy file and neither a schema's presence nor a field is a token of it. The defaults are compared because a receiver reads its default for every delivery an older sender writes: two receivers that disagreed about it would read one delivery two ways.

A variant a newer sender sends and an older receiver does not declare is still refused when it is delivered (`error.execution`, as any value a field cannot hold): the receiver's generated type has no member for it, and reading it as another variant or a default would act on a value the sender did not send. So a deployment that adds a variant upgrades its receivers before its senders use the variant; the build accepts the two revisions, since nothing it can see says which values a sender will send.

Nothing at run time checks a schema: an envelope carries `_event.data` as JSON with no schema identity, and no SCE engine produces the `typed` codec, which would bind the bytes to a schema (the Rust router refuses an envelope that carries it as `ENVELOPE_CORRUPT`). What the run time owes is what every lane's lift already does, held by the scenario `static_schema_revision` on all seven: an older sender's delivery reads each field it lacks as the receiver's default, and a newer sender's added fields are walked past by an older receiver. The world simulation runs it between two builds (`backends/rust/world/tests/two_builds_of_one_schema_exchange_one_event.rs`, machines generated from two revisions of one schema exchanging one event each way), and the build-time rule is held by `sce-build/tests/event_schema_kind.rs`.

---

## 8. Protocol Mapping

How SCXML concepts map to each transport protocol. Each cell represents the native API call that the corresponding transport codegen template generates:

| SCXML Concept | SOME/IP | Zenoh | DDS | gRPC | CAN | Shared Mem |
|--------------|---------|-------|-----|------|-----|------------|
| `<send>` | Request/Fire&Forget | Put(key) | Write(topic) | Unary RPC | Frame TX | Ring buffer write |
| `<send>` + response | Request/Reply | Get(key) | Request/Reply | Unary RPC | N/A | Futex signal |
| `<invoke>` | Service Offer | Declare Publisher | Create Writer | Bidi Stream | N/A | Fork + SHM |
| Event receive | Notification | Subscribe(key) | Read(topic) | Server Stream | Frame RX | Ring buffer read |
| `done.invoke` | Service Down | Undeclare | Dispose | Stream End | N/A | Process exit |
| `error.communication` | TIMEOUT/NACK | Disconnected | Lost Writer | UNAVAILABLE | Bus-off | SIGPIPE |
| Target format | service:instance | key/expression | domain/topic | host:port/svc | bus:id | /dev/shm/name |

### 8.1 Communication Pattern Semantics

Protocol Mapping (above) shows per-transport API calls. Communication Pattern Semantics define the **transport-agnostic event vocabulary** that SCXML authors use. Each transport template maps these patterns to native API calls.

| SCXML Event Pattern | Semantics | Example |
|---|---|---|
| `service.request` | Request/Response — expects reply | Method call, RPC |
| `service.response` | Reply to a prior request | Method return |
| `service.fire_forget` | One-way send, no reply expected | Notification, command |
| `event.subscribe` | Register interest in a topic/event group | Pub/Sub setup |
| `event.notification` | Received event from subscription | Pub/Sub delivery |
| `field.get` / `field.set` | Read/write a named data field | Property access |

These patterns enable **deploy.yaml-only middleware switching**: the same SCXML event patterns map to different native APIs depending on the transport binding. SCXML documents never reference transport-specific concepts.

**Wire values 10 to 13 carry a subscription to a published value** (amended by ADR 0152, decisions D4 and D6): `valueSubscribe`, client to server, and `valueReset`, `valueChange` and `valueEnd`, server to client, carried on `https` by the exchange that carries the mailbox and not numbered in it; their data are the records of `stdlib/mesh/value_subscribe.scxml`, `value_reset.scxml`, `value_change.scxml` and `value_end.scxml`. A machine names a subscription as it does on every transport, `event.subscribe.X` and `event.unsubscribe.X`, and is given the value as `field.notify.X`: the whole value, as one event through the platform's external event queue, for each change the client core takes in. The pages and the changes are how the wire carries it, and the machine never sees them, so the same SCXML is valid whichever binding carries the subscription. The `https` row of the matrix below carries no PubSub, since `https` keeps no subscription of an event: the build's capability check admits `event.subscribe.X` and `event.unsubscribe.X` over it only where the target's `subscribable:` lists `X` and that entry's audience holds the sender, and refuses every other as it refuses any pattern a transport does not carry. The Rust host core carries them (§22.3, §22.8): its server judges each `valueSubscribe` and answers what each subscription is owed, and its native client names each subscription with its cursor in every request and tells the machine what it takes in; a refused subscribe, and an end the client did not ask for, reach the machine as §16.7 row 2 (`error.communication`). Every other host core drops one before its engine, and a machine that publishes values, or whose instances may subscribe to them, is refused by every other backend (`mesh/codegen-subscriptions-unsupported`). A browser page is no instance of an open machine, and subscribes to none.

SCE does **not** introduce continuous cross-session state sharing, synchronous remote state reads, or shared mutable datamodel. Those primitives would violate W3C §3.12 run-to-completion and the datamodel isolation that the "Same SCXML, Three Domains" claim (§1) rests on. MMO-style "replication" in the sense of Unreal Engine `UPROPERTY(Replicated)` or Unity NetCode — magic shared variables auto-synced across the network — is an **external game-netcode layer** responsibility (e.g., a `sce-game-netcode` adapter repo), not an SCE core feature. The terms collide; the semantics do not.

### 8.2 Transport Capability Matrix

Not all transports support all communication patterns, and pattern support is
only one of the dimensions on which they differ. sce-build validates every
dimension below at build time.

The rows are transports and the columns are dimensions, which is the direction
an author reads it: the question at a binding site is "what does *this*
transport give me", not "which transports supply req/reply". Each cell is the
corresponding field of that transport's `TransportDescriptor`
(`sce-build/crates/emit/src/mesh/transport/mod.rs`), and `mesh::transport::tests::spec_matrix_matches_the_registry`
renders this table from the registry and fails if the two disagree — a
capability table maintained by hand drifts the first time a flag flips.

Patterns are abbreviated **R**equestReply, **F**ireForget, **P**ubSub,
Field**A**ccess. "Order-repr" is whether a per-receiver sequence is meaningful
on the wire at all (CAN broadcast has no such notion), which is a different
question from whether the transport *supplies* ordering.

<!-- BEGIN transport-capability-matrix (generated from the registry) -->
| Transport | Core | Impl | Patterns | Required fields | Dedup | Ordering | Order-repr | Pool shape | Pool member | §13 subscribe | §10.10 buffer | Multi-inst server | Inter-partition IPC | Cross-target reply | Open instances | Server deadline |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `local` | C++ template | yes | RFPA | — | yes | yes | yes | None | None | no | no | no | no | yes | no | Unsupported |
| `shm` | C++ template | yes | F | — | yes | yes | yes | None | None | no | no | no | yes | no | no | Unsupported |
| `custom_tcp` | C++ template | yes | RFPA | `connect:` | yes | yes | yes | None | None | yes | no | no | yes | no | no | ActiveError |
| `someip` | C++ template | yes | RFPA | — | no | no | yes | Bounded | TypedInstanceId | yes | yes | yes | no | yes | no | ActiveError |
| `zenoh_keyexpr` | C++ template | yes | RFPA | `key:` | no | no | yes | Open | StringSegment | yes | yes | no | no | no | no | DropSilently |
| `dds` | C++ template | yes | RFPA | `topic:` | no | no | yes | Bounded | StringSegment | yes | no | no | no | no | no | ActiveError |
| `can` | C++ template | no | FA | — | no | no | no | None | None | no | no | no | no | no | no | Unsupported |
| `wss` | host core | yes | RF | — | no | no | yes | None | None | no | yes | no | no | no | no | Unsupported |
| `zenoh_inbox` | host core | yes | RF | — | no | no | yes | None | None | no | yes | no | no | no | no | Unsupported |
| `store` | host core | yes | RF | — | yes | yes | yes | None | None | no | no | no | no | no | no | Unsupported |
| `https` | C++ template, host core | yes | RF | — | no | no | yes | None | None | no | yes | no | no | no | yes | Unsupported |
| `http_api` | host core | yes | R | `listen:`, `path:`, `authenticator:` | yes | yes | yes | None | None | no | no | no | no | no | no | Unsupported |
<!-- END transport-capability-matrix -->

If SCXML uses a pattern that the bound transport does not support, sce-build emits a **build error** with the specific pattern/transport mismatch. The same holds for every other column: a deploy.yaml asking for something the row does not offer is rejected at parse or codegen time, never silently degraded.

**DDS realization.** DDS is the one in-tree transport whose patterns ride a *derived* set of topics rather than a single addressable endpoint. A binding names one topic; the reply leg is `<topic>_Reply` and the notification leg is `<topic>_Event`, derived at emission time. A request topic therefore cannot be paired with an unrelated reply topic — there is no field in which to express that.

Four consequences are normative, because they change what the transport guarantees rather than merely how it is built:

1. **QoS follows from what each leg means, not from the deployment.** Request and reply are RELIABLE + KEEP_ALL + VOLATILE: a server that joins late must not be handed a backlog of stale requests. Notifications are RELIABLE + KEEP_LAST(1) + TRANSIENT_LOCAL, which is the DDS-native expression of the current-value contract a SOME/IP field carries — a subscriber that joins after the last publish still receives that value. Leaving these to deploy.yaml would make a wrong combination a silent runtime degradation rather than a build-time question — which is why the `qos:` overlay in point 3 cannot express any of them.

2. **Every reader ignores its own participant.** One participant hosts every binding on a device, so without `IGNORE_LOCAL(participant)` a device reads its own writes and a co-located client and server each receive the other's traffic *and* their own. This is a correctness gate, not a tuning knob.

3. **What a deployment may add, and what it may not.** The eleven policy settings above are derived, and none of them is declarable: `transports.dds.qos:` cannot express reliability, durability, history or ignore-local, and an attempt to name one is a parse-time reject. That is the whole content of point 1, stated as a schema rather than as a convention.

   What the overlay *does* carry is the set SCE sets nowhere, so a declaration adds behaviour instead of contradicting a derivation:

   ```yaml
   transports:
     dds:
       domain_id: 71
       qos:
         notify_lifespan_ms: 3000    # LIFESPAN, notification writer
         latency_budget_ms: 5        # LATENCY_BUDGET, writers and readers
         transport_priority: 10      # TRANSPORT_PRIORITY (Cyclone → DSCP)
         partition: "sce/lab7"       # PARTITION, device publisher + subscriber
   ```

   `notify_lifespan_ms` is the natural companion to TRANSIENT_LOCAL, which otherwise hands a late joiner a current value of unbounded age; `partition:` is a second isolation dimension alongside `domain_id` that costs no extra participant, and a mismatch is loud by construction because non-intersecting partitions simply never match. Declaring a value that is already the DDS default (a zero duration, an empty partition) is rejected — it reads as a setting while changing nothing (`mesh/deploy-invalid-dds-qos`).

   DEADLINE and LIVELINESS are deliberately **absent**. Both are observable only through a status listener this transport does not install, so offering them would advertise a knob whose effect nothing reports — the same false advertising the derivation above exists to prevent. They become expressible when the listener is wired, not before.

4. **A subscription is its reader.** `event.subscribe.X` creates the notification reader and `event.unsubscribe.X` destroys it; neither is a write. A publisher learns of both through DDS discovery, so there is no unsubscribe message on the wire that could be lost — the same property `custom_tcp` gets from holding the connection (§10.4.4), reached from the discovery model instead.

Unlike a connection-oriented transport, DDS cannot make the responder identity structural: a reply is published on the reply topic and matched by correlation, so the server keeps the set of correlations it has admitted and refuses to publish a reply for one it never handed out. That is weaker than `custom_tcp`'s stream gate — the reply topic is not private to one peer — and it is stated here rather than left implied.

### 8.3 Realization Status

The capability matrix above is enforced, not aspirational: a pattern a transport does not implement is a **hard build error**, so no deployment reaches runtime with a pattern that would silently degrade.

- **`service.fire_forget`**: realized end-to-end across local/shm/someip/zenoh_keyexpr/custom_tcp/dds.
- **`service.request`**: realized over someip (`create_response`), zenoh_keyexpr (`Query::reply`) and custom_tcp (the reply is written on the stream the request arrived on, §10.4.4) and dds (a publish on the derived `_Reply` topic, §8.2) with wire-level correlation through the pending-RPC table; `local` replies in-process via `linkTo` → `dispatchToSession`.
- **`event.subscribe`**: realized over someip eventgroups, zenoh_keyexpr pub/sub, custom_tcp connection-held subscriptions (§10.4.4) and dds notification readers (§8.2), including unsubscribe and subscriber-refresh lifecycle.
- **`field.get` / `field.set`**: realized over someip, zenoh_keyexpr, custom_tcp and dds — on dds through the same paired reply leg `service.request` uses, which is why the two were never separable. `shm` advertises `[FireForget]` only — it is a unidirectional ring with no reply path, so `field.get` over `shm` is rejected at build time rather than advertised falsely.

Enforcement lives in [`sce-build/crates/emit/src/mesh/topology.rs::validate_pattern_capability`], which returns `PatternViolation` for any pattern outside the target transport's advertised capabilities; `codegen.rs` additionally rejects a transport marked `implemented: false`.

**Server-side correlation.** A server role cannot answer from inside its inbound handler: the engine replies later, on its own step thread. Every server-capable transport therefore stashes the arriving request — the vsomeip message, the Zenoh `Query`, the duplex link — under a correlation id, and matches the engine's reply against it.

The requester is **not** required to supply that id. A request issued by `<invoke type="sce:mesh-rpc">` carries one in `invoke_id`, and a SOME/IP client stamps `correlation_id`, but a plain `<send event="service.request.X">` carries neither: nothing in §8.1 obliges a requester to mint a correlation. The server therefore establishes one — reusing whichever the request already carried, and minting a fresh UUID v7 when it carried none.

The established id is written onto **both** `correlation_id` and `invoke_id`. `correlation_id` is what the reply is looked up by; `invoke_id` has to carry the same value because it is the only envelope field that makes the round trip through the engine (§10.7). A server that stashes under a minted id without also seeding `invoke_id` strands every reply whose request had no invoke lifecycle: the reply reaches the correlation lookup with nothing to match, and — on a transport that also publishes notifications — leaks onto the publish path instead of returning to the requester.

---

## 9. Remote Invoke Semantics

`<send>` is fire-and-forget — it maps naturally to remote messaging. `<invoke>` is fundamentally different: it creates a **stateful parent-child session** with lifecycle management. This section defines how `<invoke>` works across device boundaries.

### 9.1 Local vs Remote Invoke

| Aspect | Local `<invoke>` | Remote `<invoke>` |
|--------|-----------------|-------------------|
| Child creation | Same process, new SM instance | Remote process, coordinated via transport |
| Session ID | Runtime-assigned, in-memory | Globally unique, shared across devices |
| `<param>` passing | Direct memory reference | Serialized via generated transport code |
| `<finalize>` data | Direct memory access | Deserialized from transport payload |
| `done.invoke.*` | Internal event queue | Transport-delivered event |
| `<cancel>` | Direct call to child | Transport-delivered cancel request |
| Parent crash | Child auto-terminates (same process) | Child must detect via heartbeat/timeout |

### 9.2 Session ID Management

Remote invoke requires globally unique session IDs to correlate parent-child relationships across devices:

```
Parent (Device A)                    Child (Device B)
  |                                    |
  |-- invoke(session_id:               -->|
  |     "A:brake:<invoke_id>")          |
  |   type="scxml"                     |-- creates child SM
  |   src="motor_control.scxml"        |   with that same session id
  |                                    |
  |<-- events with session_id ---------| 
  |   (finalize can extract data)      |
  |                                    |
  |<-- done.invoke.<invoke_id> --------|  (child reaches final state)
```

Session ID format: `<parent_machine>:<invoke_id>` — deterministic, no UUID overhead in Static mode. §9.6.1 states the same format alongside the wire that carries it; this section states only the requirement it serves.

Two components, not three. **No device component**: deploy.yaml rejects a machine name that appears on more than one device (`DuplicateMachine`), so the machine name already identifies its device uniquely across the whole deployment. Naming the device as well would put a second copy of the topology in every session id, and a session id that disagreed with deploy.yaml about where a machine lives would be unresolvable at the receiver.

**Invoke id, not a session-local counter**: the relationship already has an identity. The parent keys its live-invoke table on the SCXML invoke id (§scxml-6.4.1 `stateid.platformid.index`), `done.invoke.<invoke_id>` is named after it by W3C SCXML 6.4, and every wire-16/18 envelope carries it so the parent can match `<finalize>` and `autoforward`. Deriving the session id from it means the two can never disagree; a counter would be a second identity to keep in sync. Note the session id and the `done.invoke.*` suffix are therefore different strings — the event is named by the invoke id alone, while the session id qualifies it by parent machine so it stays unique across the mesh.

### 9.3 Remote Invoke Lifecycle

```
Parent sends INVOKE_REQUEST via generated transport code
    |
    v
Child device receives INVOKE_REQUEST
    |
    +-- Child SCXML not found on target device
    |   -> error.execution with reason: "INVOKE_SRC_NOT_FOUND"
    |      (delivered to parent via transport, enters parent's external queue)
    |
    +-- Child SCXML found, creates child SM instance
        |
        +-- Child fails during initialization (e.g., datamodel error)
        |   -> error.execution with reason: "INVOKE_CHILD_INIT_FAILED"
        |      + done.invoke.<id> (child never reached a stable state)
        |
        +-- Child SM runs normally, sends events back to parent via generated transport code
            |
            v
        Parent receives child events into external queue, <finalize> processes them
            |
            +-- Child reaches <final>: sends done.invoke.<id> to parent
            |
            +-- Parent exits invoking state: sends INVOKE_CANCEL to child
            |
            +-- Child device crashes: parent detects via transport error
            |   -> error.communication with reason: "INVOKE_CHILD_LOST"
            |
            +-- Transport failure during child operation
                -> error.communication with a §16.7 transport reason
                   (TRANSPORT_UNAVAILABLE / SEND_FAILED / DELIVERY_EXHAUSTED)
                   (parent must decide whether to retry or transition to error state)
```

Invoke-specific errors follow W3C SCXML error naming:
- `error.execution` — invoke setup failures (src not found, init failed)
- `error.communication` — transport/runtime failures after child is running

`error.communication` reasons on this path are **not** owned by this section. §16.7 declares its reason catalogue closed ("new reasons require a spec revision") and requires every transport implementation to map native errors onto a catalogue entry, so an invoke-specific transport reason would be unreachable by construction: the transport layer that observes the fault has no way to know an invoke sits above it. `INVOKE_CHILD_LOST` is the one exception and it is a §16.7 entry (row 5), raised by the peer-down path rather than by a send failure. A transport fault during child operation therefore surfaces as row 1, 2, or 3 with `invoke_id` carried in the §10.7.1 baseline fields, which is what lets a parent correlate it back to the invoke.

### 9.4 Limitations

Remote `<invoke>` inherits all distributed system constraints:

- `<finalize>` data arrives asynchronously — parent may have transitioned before data arrives. Per W3C SCXML semantics, if the parent has already exited the invoking state when child data arrives, `<finalize>` is not executed and the data is discarded. This behavior applies identically to remote invoke: the runtime drops late-arriving child events for sessions whose parent has exited the invoking state.
- `done.invoke` delivery is not guaranteed unless the deploy.yaml binding for the invoked machine is configured with reliable QoS
- `<cancel>` is best-effort over unreliable transports
- Child cannot access parent's data model (no shared memory across devices)

### 9.5 `<invoke type="sce:mesh-rpc">` — short-lived RPC

`sce:mesh-rpc` is an **implementation-defined invoke type** (W3C §6.4 explicitly reserves `type` for implementation URIs). Unlike `type="scxml"` which spawns a full child session, `mesh-rpc` is a single request/single reply RPC modeled on top of W3C invoke lifecycle events (`done.invoke.ID`, `error.invoke.ID`, `<cancel>`).

**Semantics**:

| Aspect | `type="scxml"` (§9.6) | `type="sce:mesh-rpc"` |
|---|---|---|
| Child session | Full state machine, long-lived | None — stateless RPC handler |
| `_event` stream from child | Multiple events possible | Single reply event only |
| `<finalize>` | Called per child event | Not invoked (no event stream) |
| `done.invoke.ID` | Raised when child reaches `<final>` | Raised when RPC reply arrives |
| `error.invoke.ID` | Raised on child error or transport loss | Raised on timeout or `RpcStatus != Ok` |
| `<cancel>` | Terminates child session | **Benign drop**, local only: the correlation entry and the armed deadline are erased, and a reply that arrives later finds no entry and is dropped. No envelope reaches the wire — propagating the cancel to the peer as an `RpcStatus::Cancelled` envelope is not implemented |
| Correlation | `invoke_id` throughout session | `invoke_id` single round trip |
| Reserved `<param>` names | None | `_mesh_event` (request event name), `_mesh_deadline_ms` (timeout). See reserved-name rule below. |

**Reserved `<param>` names** (codegen metadata, stripped from the request payload):

| Name | Meaning | Required |
|---|---|---|
| `_mesh_event` | SCXML event name of the request (e.g. `'service.request.compute_force'`) | Yes |
| `_mesh_deadline_ms` | Request timeout in milliseconds (integer). Absent ⇒ no deadline | No |
| `_sce_deadline_ms` | Alias of `_mesh_deadline_ms` — the name a host-run `<invoke>` gives its deadline, so a document spells a deadline one way whichever invoke type it names. At most one of the two may appear. | No |

A deadline value, under either name, is one or more ASCII digits, optionally followed by `.` and one or more `0`, within a signed 64-bit count — the grammar every runtime applies to a host-run invocation's deadline, held to one table (`sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json`). A sign, whitespace, an exponent or a digit separator is refused at build time.

The `_mesh_` prefix is W3C-identifier-safe and highly unlikely to collide with natural SCXML author payloads. Any additional `_mesh_*` name is reserved for future metadata; `sce-build` rejects **unknown** `_mesh_*` names at build time.

**Reserved-name conflict is a build-time hard error**: an author cannot shadow a `_mesh_*` reserved name with a business payload. `sce-build` fails:
```
error: <param name="_mesh_event"> is reserved metadata for <invoke type="sce:mesh-rpc">.
       Rename your payload parameter (for example, "event_data") or nest it under
       a non-reserved object name.
```

The mesh envelope's `type` (CBOR key 2) is always populated from `_mesh_event`; it is not taken from any author-named `<param>`.

**Target selection — `src` vs `srcexpr`**:

`<invoke type="sce:mesh-rpc">` accepts exactly one of `src` (static `#<machine_name>`, resolved at build time) or `srcexpr` (datamodel expression, evaluated at `<invoke>` entry). Both absent or both present is a build-time hard error. This mirrors W3C §6.4 for `type="scxml"` but applies narrowly to `sce:mesh-rpc`; the two invoke types do not share semantics — a `sce:mesh-rpc` `srcexpr` selects a remote target by name, not a child SCXML session.

| Form | Resolution point | Target must match |
|---|---|---|
| `src="#<name>"` | Build time | A static deploy.yaml binding |
| `srcexpr="<expr>"` | Runtime at `<invoke>` entry | A static deploy.yaml binding whose key the expression resolves to |

The `srcexpr` expression must evaluate to a string of the form `"#<machine_name>"`. Evaluation follows the datamodel's standard expression pipeline; the resulting name is looked up in static topology. If the name does not match any binding at runtime, `error.execution` is raised immediately with `_event.data.reason = "invokeSrcNotFound"` (§10.7.1) — no retry or wait. No envelope is emitted, so no wire `RpcStatus` applies. Authors who need wait-for-peer semantics must encode the wait in SCXML (`<transition cond="...">` gating the `<invoke>`).

**Error event class for `sce:mesh-rpc`** — three tiers, keyed on whether an envelope reached the wire:

| Failure class | Event | Where the status surfaces |
|---|---|---|
| Pre-envelope setup failure (binding miss, pool instance out-of-range, srcexpr shape violation, unknown method on target) | `error.execution` | `_event.data.reason` per §10.7.1 (catalogue: `invokeSrcNotFound`, etc.) |
| Reply arrived with `rpc_status != Ok` (including synthetic deadline reply) | `error.invoke.<id>` | `_event.data.reason` = the `rpc_status` (CBOR key 10) by its declared name, per §10.7.1 `errorName: "invoke"` |
| Transport-layer fault after send (peer partitioned, backpressure drop, delivery exhausted) | `error.communication` | `_event.data.reason` per §16.7 catalogue |

The W3C foreign-processor fallback (see the **Graceful degradation** paragraph below) raises `error.execution` on unknown invoke type; the pre-envelope tier above is the native counterpart, so author handlers of the form `<transition event="error.execution">` work identically whether the processor is SCE or a reference W3C 1.0 impl for this class of fault.

**`srcexpr` does not imply runtime peer discovery.** It only allows the author to pick among already-declared bindings at runtime. For a runtime-varying *instance of a bound service*, use the binding-value-field placeholder mechanism (§14.4) together with a static `src`.

**A `<send targetexpr>` picks among the same bindings.** A `targetexpr` is routed as the same value written in `target` is (W3C §6.2.4), so a send whose `targetexpr` may name a peer — no `typeexpr`, and a `type` that is absent or the SCXML Event I/O Processor, the predicate §19 applies — may name any binding deploy.yaml declares for the machine. A generated router therefore carries a route to every declared binding, and classifies the send's `event` by its name (§8.1) exactly as a written send of that event, so a reply named this way is an `RpcReply` its requester can retire. A value that names no declared binding reaches no route. A send whose event is an `eventexpr` still gives every binding its route, but its pattern is not known at build time and it is sent as `FireForget`; the build says so. Event coverage (§7.2) judges written `(target, event)` pairs only, and is unaffected by these sends. The host routers (§19) route such a send by the same rule at run time.

**Deadline precedence** (per-invoke `<param>` vs deploy.yaml binding-level):

| Source | Scope | Precedence |
|---|---|---|
| `<param name="_mesh_deadline_ms">` on `<invoke>` | This specific invoke instance | **Authoritative** — wins on conflict |
| `deploy.yaml bindings.<target>.deadline_ms` | Every request to this target | Fallback when `<param>` is absent |
| Transport-native deadline (e.g. DDS `deadline:` QoS) | All traffic through this transport | Applied in parallel by the transport stack; **not** combined with the two above |

Rule: the `<param>` value, if present, **overrides** any deploy.yaml binding-level deadline for this one invocation. Transport-native deadlines from QoS are independent — they enforce delivery SLAs, not RPC response timeouts. Diagnostic: when both `<param>` and deploy.yaml deadline exist with different values, `sce-build` emits an informational notice; it is not an error because per-invoke override is expected usage. The binding-level key is read on a binding that carries a request; on one that carries one-way sends, over the store (§10.11) or to a causal group (§10.12), it would bound nothing, and it is refused when the deployment is read (`mesh/deploy-deadline-on-one-way-binding`; ADR 0182, decision D5).

**Wire mapping**:
- Request: envelope with `pattern=RpcRequest`, `invoke_id=<a UUID v7 the requester mints for this invocation>`, `type=<value of _mesh_event>`, `data=<param payload excluding _mesh_* reserved names>`, `deadline_unix_ms=<now + effective deadline>` (effective deadline = `_mesh_deadline_ms` if present, else deploy.yaml binding-level, else absent).
- Reply: envelope with `pattern=RpcReply`, `invoke_id=<matching>`, `rpc_status=Ok|…`, `data=<reply payload>`.
- Cancel: nothing on the wire (benign drop, see the `<cancel>` row above). The wire value `RpcStatus::Cancelled = 1` is reserved for a future cancel propagation, which would send `pattern=RpcReply`, `invoke_id=<matching>`, `rpc_status=Cancelled`, empty data.

The wire `invoke_id` is **not** the SCXML invoke id. The requester mints it per invocation as the correlation and deadline key, separate from the envelope `id` that keys dedup and retry, so the two never collide in the shared deadline scheduler. The SCXML invoke id never crosses the wire: it stays with the requester and surfaces as `_event.invokeid` below.

**Runtime mapping to `_event`** (on reply delivery to parent):
- `_event.name` = `done.invoke.<id>` (success) or `error.invoke.<id>` (non-Ok status)
- `_event.data` = deserialized reply payload (for success) or the structured error object defined in §10.7.1 with `errorName: "invoke"` (for error)
- `_event.invokeid` = the SCXML invoke id
- `_event.origin` = `mesh://<envelope.source>` (URI form per §10.7)
- `_event.origintype` = `"sce:mesh-rpc"`
- `_event.sendid` = undefined (RPC reply, not a `<send>`)

**Graceful degradation**: a foreign W3C SCXML 1.0 processor that does not understand `sce:mesh-rpc` raises `error.execution` per §6.4.1. The document author may catch this with `<transition event="error.execution">` for local fallback logic. The structured `_event.data` payload for such errors follows the convention in §10.7.

#### 9.5.1 Server response deadline — `server.response_deadline_ms`

Everything above bounds the *requester's* patience. This clause bounds the *responder's*, and the two are different resources: the deadlines above decide when a caller gives up waiting, while this one decides when the server stops holding the state it needs in order to answer at all.

Every server arm parks something between receiving a request and emitting the paired response — the inbound `vsomeip::message` that `create_response` will need, the inbound `zenoh::Query` that `reply` will consume. That entry is retired by `handleServerResponse`. If the engine never emits the paired response — the handling state was left before `<send event="service.response.X">` ran, a guard rejected the request, the document simply has no transition for it — nothing retires it, and the entry lives until process exit. A long-running server accumulates one leak per abandoned request.

```yaml
machines:
  motor:
    server:
      transport: someip
      service: motor_control
      response_deadline_ms: 500     # opt-in; absent ⇒ no deadline armed
```

The knob is **transport-neutral by name because what it bounds is transport-neutral**. What differs per transport is the *notice* the requesting peer gets when the deadline elapses, recorded in the transport registry as `TransportDescriptor::server_deadline_notice`:

| Transport | Notice | What the requester observes |
|---|---|---|
| `someip` | `ActiveError` | SOME/IP `MT_ERROR` (0x81) with return code `E_TIMEOUT` (0x06), carrying a `MeshEnvelope` whose `rpc_status` is `DeadlineExceeded` and whose `rpc_error_message` names the abandoned call |
| `custom_tcp` | `ActiveError` | The same `MeshEnvelope`, framed by SCE and written back on the stream the request arrived on (§10.4.4) — the stashed `pending_server_links_` entry, so the notice reaches the connection that asked and no other |
| `dds` | `ActiveError` | The same `MeshEnvelope`, published on the reply topic derived from the request topic (§8.2), after the admitted correlation is erased so a late engine response cannot publish a second answer |
| `zenoh_keyexpr` | `DropSilently` | The stored `zenoh::Query` is destructed; the client's `session.get` `on_drop` closure fires and delivers `RpcStatus::Unavailable` |
| `local`, `shm`, `can` | `Unsupported` | The knob is rejected at parse time (`mesh/deploy-invalid-server-response-deadline`) rather than accepted into a router that would ignore it |

The `ActiveError` / `DropSilently` split is a property of the protocols, not a policy choice. A `zenoh::Query` exposes `reply` and destruction with nothing in between, so dropping it is the strongest signal the query model admits. The three active arms each have somewhere to put an answer, and they get there by different routes: SOME/IP reserves a message type and a return code for exactly this condition; custom_tcp defines its own framing, so the notice is an ordinary frame and what makes it correct is its route rather than a field; DDS has a reply topic paired with the request topic. The consequence is the same in all three and is the only part the author sees — the timeout is *reported* rather than inferred, which is what lets the requester distinguish "the server gave up" from "the server vanished". Two conditions that a silent drop renders identical.

**Where the arms are and are not the same.** The notice envelope is built once — id, `source`, `type = error.rpc.deadline`, both correlation fields, `rpc_status = DeadlineExceeded`, and a `rpc_error_message` naming the abandoned call and the deadline it exceeded — and only its delivery branches per transport. What does differ is *when the abandoned call's name is known*: a SOME/IP method handler is registered per (service, instance, method), so the name is a build-time constant, while custom_tcp and DDS route every inbound request through one callback and copy `env.type` into the timer closure at arm time. The copy is made on the inbound thread, so nothing allocates inside the `noexcept` scheduler callback, and the name survives the envelope being handed to the engine.

**Reference position.** Neither vsomeip nor AUTOSAR `ara::com` arms a server-side deadline at all: both offer only a client-side future timeout, so in both the server's request handle stays parked indefinitely and the caller cannot tell an abandoned call from a lost datagram. The same hole appears wherever a request/reply middleware exposes only the requester's timer. SCE arms the deadline from a deploy.yaml declaration and answers through whatever channel the transport provides — a reserved protocol slot where one exists (SOME/IP), the request's own return path where SCE owns the framing (custom_tcp), the paired reply topic where the reply is a publication (DDS). Only `zenoh_keyexpr`, whose query model has no server-authored failure channel at all, is left with the silent release.

**Requester-side delivery.** A reply carrying a non-Ok `rpc_status` is still an answer, so it retires the correlation entry — but it is **not** renamed to the binding's declared reply event. Renaming it would hand the author's `<transition event="service.response.X">` an envelope whose payload is empty because the call never happened, i.e. report a false success. The peer names the outcome in the envelope's `type`, and that name survives:

```xml
<transition event="service.response.compute_force" target="done"/>
<transition event="error.rpc.deadline"             target="giving_up"/>
```

`_event.data` carries `rpc_error_message` (which call was abandoned, and the deadline it exceeded); `_event.invokeid` carries the correlation id. An author who declares no matching transition drops the event under ordinary W3C semantics — the same contract `error.communication` has. A request issued through `<invoke type="sce:mesh-rpc">` instead resolves through the correlation table and surfaces as `error.invoke.<id>` with `rpc_status = DeadlineExceeded`, per the reply mapping above.

**Validation.** Two parse-time rejections, both emitting `mesh/deploy-invalid-server-response-deadline`:

1. Below the floor (10 ms). A value under it races typical engine macrostep latency and would expire every inbound request before the engine could respond. The floor is a property of macrostep latency, so it applies to every transport.
2. On a transport whose registry entry reads `Unsupported`. The diagnostic names the transports that do realise the deadline rather than only stating that this one does not.

The remaining `Unsupported` entries are structural rather than pending work. `local` dispatches in-process, so the reply leg runs on the caller's own stack and there is no parked handle to release; `shm` and `can` carry no `RequestReply` capability, so there is no server arm at all. The dimension continues to state what is realised end-to-end rather than what is reachable, so a new arm moves the registry entry and the fixture together or not at all.

**Requester-side correlation.** A reply retires the correlation entry the request registered, and only a peer in the request binding's responder set (§14.6) may do so — the same one-shot rule on every transport. What identifies the responder is structural, never `env.source`, which the sender writes: SOME/IP uses the handler registered per (service, instance, method), custom_tcp uses the stream the request left on, and DDS uses the endpoint — one client reads only the reply topic derived from its own target's `topic:`, so arrival on it *is* that target. A reply from outside the set raises §16.7 row 14 and leaves the entry live, so the request stays answerable.

**Cancel ordering.** `handleServerResponse` cancels the timer *before* erasing the pending entry, so a timer cannot fire between the lookup and the erase and answer `MT_ERROR` for a request that is being answered normally. On shutdown the flag-set and scheduler drain precede every transport teardown, and every active arm depends on that order: the notice is an outbound send on transport state the teardown is about to destroy — a stopped vsomeip application, a shut-down TCP listener, a released DDS writer. Draining first means the last callback has already returned by the time any of them goes down.

**Backend coverage — two routes, one per backend.**

Every backend that emits a machine serves `sce:mesh-rpc`, by exactly one of two routes. Swift writes a statechart in part and is not in the table, which lists the backends that write one whole; what it writes of a document with a Mesh request it serves by the `host` route (the host registers `SceMesh`'s endpoint through `registerMeshRpcInvoker`), and what it does not write it refuses by name before the invoke is reached:

- **generated** — the backend's embedded tree carries `tools/codegen/templates/mesh/<dir>/`, which generates the machine's own `TransportRouter`; the invoke lowers into that router's `performMeshInvoke`.
- **host** — the build lowers the invoke to a host-served `<invoke type="sce:mesh-rpc">` (§mesh-19, `host_processor_analyzer::lower_mesh`), which the host's Mesh router runs through the runtime's dedicated mesh-rpc door. The reserved `_mesh_event` and `_mesh_deadline_ms` travel to the router as literal `<param>`s ahead of the author's own; the target travels as `src`, or as `srcexpr` evaluated when the invocation starts. The manifest reports `needs_mesh_router: true`.

Until the host route served requests, every backend without a generated router refused the invoke at build time (`reject_mesh_rpc_in_unsupported_lang`), because its parser accepts the invoke and its templates would otherwise have emitted a machine whose `<onentry>` ignored it. That gate is retired: no backend can reach its templates with a request it drops. The removal site in `sce-build/crates/emit/src/generator.rs` records why, as `<sce:action>`'s does.

<!-- sce:mesh-rpc-backends — parsed by sce-build/tests/mesh_rpc_backend_contract.rs -->

| `--lang` | Template directory under `tools/codegen/templates/mesh/` | Route |
|---|---|---|
| `cpp` | `cpp/` | generated |
| `rust` | `rust/` | host |
| `kotlin` | `kotlin/` | host |
| `go` | `go/` | host |
| `python` | `python/` | host |
| `c11` | `c/` | host |

The table is the contract, and `sce-build/tests/mesh_rpc_backend_contract.rs` holds it to three things: its `generated` rows are exactly the tracked template directories, its `host` rows are exactly the backends `routes_mesh_through_host` names, and every backend generates this section's fixture (`tests/mesh/brake_invoke.scxml`) — a `host` row with `needs_mesh_router: true` on its manifest and the type in its output, so a request the lowering lost cannot pass as one it served.

**Where Principle 8 stands.** `ARCHITECTURE.md` Principle 8 keeps Mesh out of the standing parity obligation and makes per-backend expansion case-by-case on demand. The host route is that expansion: it adds no transport to any backend, only a door the host's router — `sce-rust-mesh`, `sce-kotlin-mesh`, or the host's own — is registered through.

### 9.6 `<invoke type="scxml">` — full remote SCXML session (Session F)

When `type="scxml"` (or the default, which equals `"http://www.w3.org/TR/scxml/"`) is used with `src="#<machine_id>"` referring to a mesh-registered peer, SCE Mesh provides **full W3C SCXML 1.0 invoke semantics across a transport**. This is not an abbreviation — the parent/child session lifecycle and all its derived behaviors (`<finalize>`, `autoforward`, child→parent events, inline content) are preserved end-to-end.

**Implementation status (Session F)**: the full lifecycle is active over same-device shm transport. Wires 14/15/16/17/18/19 carry the W3C §6.4 parent/child session edges (diagram below); wire 20 `InvokeError` remains for instantiation-failure and transport-unavailable paths. Parent-side `<invoke type="scxml" src="#peer">` emits wire-14 `InvokeStart` at state entry, registers a child-session record keyed on the compile-time invoke id, and expects wire-15 `InvokeStarted` (child session id and endpoint stash), zero or more wire-16 `ChildEvent` envelopes (delivered with the child session's endpoint as `_event.origin` and its id as the sender, per §9.6.3), and terminating wire-18 `InvokeDone` (raises `done.invoke.<id>`) or wire-19 `InvokeCancel` (from onexit). Worker-side `WorkerSessionHost` instantiates the AOT-generated child engine on each wire-14 and ticks it at the worker's cadence, so W3C §6.4.1 ordering (child macrosteps observe as external events on the parent's next macrostep) holds by construction. Absent a deploy.yaml transport binding to the peer's device, the parent raises `error.execution` with `_event.data.reason == "SESSION_F_TRANSPORT_UNAVAILABLE"` (per the structured convention in §10.7.1) without wire traffic. Cross-device transports for scxml-remote invoke now land transport-by-transport: `custom_tcp` arrived via Sessions 1-3 of the cross-device roll-out below (L1395-L1398); `someip` arrived via Sessions 4 + 4b + 4c of the same roll-out (L1401-L1405), with single-process wire-14/18 runtime proof, the `<machine>_scxml_invoke_app_` OEM-boundary split documented in Session 4b, and the deploy-parse service-ID collision validator added in Session 4c so the 256-ID birthday-paradox boundary becomes a build-time invariant; `zenoh_keyexpr` arrived via Session 5 (L1407), riding the device-shared `zenoh_session_` because the §13 OEM boundary that motivated SOME/IP's dedicated application has no Zenoh equivalent — SCE-reserved §9.6 traffic is namespaced via the `sce/scxml_invoke/` key-expression prefix instead. The four-transport split (shm + custom_tcp + someip + zenoh) is now complete and the design reserves wire values 14-20 so that each follow-on transport (dds / can / future) adds binding wiring only, not envelope changes.

**Cross-device transport declaration — schema-side (Session 1 of §9.6 cross-device rollout, 2026-04-24)**: the parent's own `machines.<parent>.bindings["#<peer>"].transport` entry is the single source of truth for which transport targets the peer, reusing the field `<send target="#<peer>">` already consumes — no new deploy.yaml key. Classifier `classify_remote_scxml_invokes` records the declared transport on `ScxmlInvokeInfo.remote_mesh_transport` when a peer classifies as remote-mesh (cross-partition); `collect_scxml_remote_peers` publishes the typed `ScxmlRemotePeerBinding { name, transport }` on `SCXMLModel.scxml_remote_{outbound,inbound}_peers`. `validate_scxml_invoke_transport` then layers the device-identity check on top: a peer whose deploy.yaml device differs from the parent's device requires a transport declaration, and the declared transport must be both capable of crossing devices AND wired by the Session F C++ dispatch. Three failure shapes are discriminated on one diagnostic code (`mesh/deploy-scxml-invoke-cross-device-transport`) via `ScxmlInvokeCrossDeviceFailure`: `MissingBinding` (no `bindings["#peer"]` at all), `TransportIncapable` (shm / local — cannot cross a device boundary), and `TransportUnwired` (structurally capable transport like someip / zenoh_keyexpr / dds, but the C++ wire-14/20 dispatch has not yet landed for it — mirrors the §16.5 `partition-wire21-custom-tcp-unimplemented` precedent so a build-time rejection beats a runtime silent fallback). Same-device cross-partition peers keep today's implicit shm path with no declaration required — remains green across the existing ctest matrix (`mesh_session_f_*`). Session 2 of this roll-out extends `mesh_transport.h.jinja2` past the `ShmChannel<>` hardcode with per-transport wire-14/20 branches; the `TransportUnwired` rejection converts to acceptance one transport at a time as the dispatch lands, without further schema or classifier changes. Session 3 adds cross-device E2E fixtures (the donedata-matrix subset from §9.6 L1379 folded into the cross-device test axis). The runtime `SESSION_F_TRANSPORT_UNAVAILABLE` raise (above) narrows to "binding declared and wired but peer not reachable right now" once Session 2 lands — the current "no binding" case is caught earlier at build time by this validator.

**Cross-device wire-14/20 codegen — custom_tcp (Session 2 of §9.6 cross-device rollout, 2026-04-24)**: `mesh_transport.h.jinja2` drops the `using ScxmlInvokeChannel = ShmChannel<>` alias and branches per-peer on `peer.transport`. shm peers keep today's two `ShmChannel<>` members (one per direction) driven by the polling `pumpScxmlInvokeRequests` / `pumpScxmlInvokeReplies` loop. custom_tcp peers emit a single outbound `SCE::Mesh::CustomTcp::Client` (`p2c_to_<peer>_` on parent, `c2p_to_<peer>_` on worker) that dials the peer's `transports.custom_tcp.listen:` endpoint resolved by the classifier into `ScxmlRemotePeerBinding.connect_endpoint`; inbound envelopes ride the device-shared `custom_tcp_server_` whose receive callback grew a pattern switch: wire-14/17/19 stage into a per-peer mutex-guarded queue drained by the worker's pump cadence (keeps `WorkerSessionHost`'s child session map single-threaded), while wire-15/16/18/20 inline into `dispatchToSession` since `dispatchEnvelope` is already documented thread-safe for callback threads (§14.4 convention, mirrors SOME/IP / Zenoh parents). `validate_scxml_invoke_transport` removes custom_tcp from the `TransportUnwired` branch and gains a fourth failure `TransportListenMissing { transport, device }` — scxml-remote is bidirectional so both parent and peer devices need `transports.custom_tcp.listen:` for their side of the inbound stream (silent send-only otherwise). The schema reuses the existing machine-level `transports.custom_tcp.{listen,connect}` from partition wire-21 (§16.5); currently that couples one endpoint per machine (safe today because every SCE deployment is 1-machine-per-device — if multi-machine-per-device ever lands, lift the scope to `devices.X.transports.custom_tcp` without touching the binding-level shape). Session 3 adds cross-device E2E fixtures (the donedata-matrix subset from §9.6 L1379 folded into the cross-device test axis); until then the runtime code paths are exercised only by unit-level shm regressions and the validator's acceptance / rejection tests.

**Cross-device E2E fixtures (Session 3 of §9.6 cross-device rollout, 2026-04-24)**: the Session 2 L1397 promissory "runtime code paths exercised only by unit-level shm regressions" is closed here. Stage A of Session 3 landed the ephemeral-port infrastructure: `CustomTcp::parse_endpoint` accepts the `:0` sentinel so `bind()` delegates port assignment to the kernel; `Server::local_endpoint()` reads the assigned port back via `getsockname`; `TransportRouter::custom_tcp_local_endpoint()` surfaces it at the router level (narrow forwarding getter — avoids callers reaching into the private `custom_tcp_server_` unique_ptr); `CustomTcp::PortOverride::peer_connect_endpoints` + `Client::set_connect_endpoint` plumb runtime endpoints into `TransportRouter::init(PortOverride)` per custom_tcp peer; `run_two_process_fixture.sh` + `tests/cmake/two_process_test.cmake`'s `sce_register_two_process_mesh_test()` orchestrate a worker-first handshake with a `LISTEN_READY` barrier and multi-peer `LISTEN_ENDPOINT_<peer>=` fan-out, exporting each as `MESH_PEER_ENDPOINT[_<peer>]` to the parent. Stage B then wired the two gtest fixtures: `mesh_session_f_crossdev_lifecycle` splits `parent_session_f_wired` + `worker_session_f_wired` across `ecu_parent` + `ecu_worker` so the classifier emits custom_tcp wire-14/20 (SCXMLs reused verbatim from the shm baseline — crossdev variant differs only in deploy.yaml topology + per-peer `transport: custom_tcp` binding); the parent threads the worker's kernel-ephemeral port into `init(PortOverride)` (first TransportRouter-level consumer of the Stage A3 plumbing) and reaching `State::Pass` via `<transition event="done.invoke.*" target="pass"/>` confirms the full wire-14 `InvokeStart` → wire-15 `InvokeStarted` → wire-18 `InvokeDone` round-trip survives the TCP boundary. `mesh_session_f_crossdev_donedata` scales this to three worker shapes (`<param>`, primitive `<content expr>`, nested object/array/integer from the `deploy_session_f_donedata.yaml` SCXMLs) each binding its own kernel-ephemeral Server; the parent seeds a three-entry `PortOverride::peer_connect_endpoints` map in one shot and reaching Pass proves all three decoded `_event.data` payloads satisfied the existing SCXML conds — wire-byte identity to the shm baseline is structurally impossible (CBOR + length-prefix framing diverges by transport), so the equivalence is verified at the decoded-payload level. Parent Server uses a static CMake-configurable port per fixture (`SCE_TEST_CROSSDEV_LIFECYCLE_PORT` / `SCE_TEST_CROSSDEV_DONEDATA_PORT`, each `RESOURCE_LOCK` keyed so parallel ctest runs serialise on the port) because today's `PortOverride` is init-time-only; bilateral ephemeral would require a post-init endpoint-update hook on `TransportRouter`, deferred until a fixture actually needs it — the Session F path's only remaining cross-device gap after this landing.

**SomeIP scxml-invoke foundation — module boundary (Session 4 of §9.6 cross-device rollout, 2026-04-25)**: the per-transport codegen module split called out in §9.6 L1399 (b) below is introduced now, in anticipation of the third wired transport — `sce-build/crates/emit/src/mesh/transport.rs` becomes `transport/mod.rs` with sibling `shm.rs` / `custom_tcp.rs` / `someip.rs` submodules; the only helper with a current consumer (`resolve_connect_endpoint`) migrates into `transport::custom_tcp` and the sibling modules document their boundary shape so `zenoh_keyexpr` (the fourth transport) plugs in without a four-module simultaneous split. What this session deliberately does **not** land and defers to Session 4b (below): (i) the validator-accept flip for `transport: someip` on scxml-remote bindings, (ii) the C++ helper header `mesh/transports/SomeipScxmlInvokeEndpoint.h`, (iii) the `mesh_transport.h.jinja2` someip scxml-remote emission branch, and (iv) the single-process `mesh_someip_scxml_invoke_roundtrip` fixture. The four parts are coupled: validator-accept without codegen would silently route through the `else`-branch shm emission at peer member declaration and produce a runtime fault rather than a build-time diagnostic; landing the helper header without a template consumer violates the "verify before ship" rule because the helper's API shape is only pinned once a working fixture exercises it. Session 4b (L1402) lands (i)+(ii)+(iii)+(iv) as a tightly-sequenced set of commits on the same branch so the contract holds end-to-end at the merge boundary.

**SomeIP scxml-invoke runtime — wire-14/18 landing (Session 4b of §9.6 cross-device rollout, 2026-04-25)**: Session 4's four deferred parts (i)-(iv) all landed here. The C++ helper `sce/include/mesh/transports/SomeipScxmlInvokeEndpoint.h` (B1) exposes a per-peer endpoint that offers the local machine's service, registers per-wire `register_message_handler`s for wire-14..20 methods 0x0014..0x0020 (BCD-style identity mapping, drift-guarded by compile-time `static_assert`s on `methodForPattern(PatternKind) ↔ SCXML_INVOKE_METHOD_WIRE*`), and dispatches `MT_REQUEST_NO_RETURN` fireAndForget requests via `methodForPattern(env.pattern)`. Service IDs were originally derived from machine names via an FNV-1a low-byte constexpr; RFC F.X-1 replaced that with the hybrid counter + optional-pin allocator described under Session 4c below, which is collision-free by construction over `[0x8100, 0x817F]`. A Rust mirror (`sce-build/crates/emit/src/mesh/transport/someip.rs`, B2) pins the same constants + hash through unit tests so a future drift in either side trips `cargo test -p sce-build --lib` before the C++ side rebuilds. The codegen template emits one `ScxmlInvokeEndpoint` member per §9.6 someip peer plus a per-machine `<machine>_scxml_invoke_app_` (`std::shared_ptr<vsomeip::application>`) that every endpoint on that machine shares; `init()` calls `app->init()`, installs per-peer receive handlers (parent-side inline `dispatchToSession` for wire-15/16/18/20 mirroring the custom_tcp parent pattern, worker-side mutex-guarded staging for wire-14/17/19 mirroring the custom_tcp worker pattern) and spawns `<machine>_scxml_invoke_thread_` running `app->start()`. Validator `validate_scxml_invoke_transport` accepts `someip` as a fourth arm before the catch-all `TransportUnwired` (B4) — `vsomeip.json` application/service-ID collision validation remains §13's responsibility and is not duplicated. The single-process fixture `mesh_someip_scxml_invoke_roundtrip` (B5) proves the full wire-14 → wire-15 → wire-18 round-trip over vsomeip internal routing with SD disabled and parent nominated as routing manager. **Dedicated `<machine>_scxml_invoke_app_` is textbook, not incrementalism**: three forces drive the split from any per-`<send>`-target vsomeip application. (1) §13 OEM boundary — `vsomeip.json applications[*]` is OEM-owned territory; SCE does not register SCE-reserved services `0x8100..0x81FF` inside an OEM-declared application, so dedicating an SCE-named application keeps the registration boundary observable at the routing layer via the `(application, service)` tuple. (2) Failure isolation — a §9.6 peer disconnect or handler exception stays contained inside the dedicated application's callback thread and cannot block the `<send>` SOME/IP path that may carry safety-relevant traffic (e.g. brake control); vsomeip's routing_manager dispatches per `(application, service)` tuple, so the two applications are also isolated at the routing layer. (3) Service-ID responsibility split — SCE-reserved range collision detection is SCE codegen's responsibility; OEM service-ID collision detection is OEM `vsomeip.json`'s responsibility; dedicated applications make the boundary observable at the routing layer. A future "one app per machine, multiplex SCE + OEM services" alternative would violate (1) by design and is rejected. The 256-ID collision boundary (birthday paradox crosses 50% near 16 machines) is a known MVP limit — Session 4c (L1405) closes the boundary as a build-time invariant by rejecting collision-bearing §9.6 someip participant sets at deploy-parse time, so an operator never sees the runtime mis-routing path. Two-process cross-device someip is queued alongside the zenoh wire landing.

**SomeIP scxml-invoke service-ID allocation (Session 4c of §9.6 cross-device rollout, 2026-04-25; superseded by RFC F.X-1)**: the 256-ID birthday-paradox boundary called out in Session 4b's closing paragraph (above) is closed structurally rather than by detection. The original Session 4c landing was a collision *validator* over an FNV-1a low-byte projection (`service_id_for_machine` / `serviceIdForMachine`); RFC F.X-1 replaced that derivation with a **hybrid counter + optional author pin** allocator (`assign_invoke_service_ids` in `sce-build/crates/emit/src/mesh/transport/someip.rs`) over the disjoint sub-range `[0x8100, 0x817F]`, and deleted the hash helpers along with the collision validator they existed to guard: a counter is collision-free up to its 128-slot ceiling by construction, so there is no collision left to detect. What survives at parse time is `validate_someip_scxml_invoke_service_ids`, which rejects the three failure shapes the allocator *can* produce — `mesh/deploy-someip-scxml-invoke-service-id-overflow` (more participants than slots), `mesh/deploy-someip-scxml-invoke-service-id-pin-out-of-range` (an author pin outside the sub-range), and `mesh/deploy-someip-scxml-invoke-service-id-pin-collision` (two author pins on one slot). The liveness ranges `[0x8180, 0x81FF]` carry the same three-shape family through `validate_someip_liveness_service_ids`. **Why structural beats detected**: a validator over a hash can only report a collision the author must then work around by renaming a machine; the counter never produces one, and the optional pin keeps the stability a hash was wanted for. **Author pins are the only source of collision**, which is why they are the only thing left to validate.

**Zenoh scxml-invoke runtime — wire-14/18 landing (Session 5 of §9.6 cross-device rollout, 2026-04-25)**: the four-transport split closes here. The C++ helper `sce/include/mesh/transports/ZenohScxmlInvokeEndpoint.h` exposes a per-peer endpoint that takes a non-owning reference to the device-wide `zenoh_session_`, declares one `zenoh::Publisher` on the local role's key-expression and one `zenoh::Subscriber` on the peer role's key, and dispatches via `Publisher::put` with reliability options pinned to `Z_CONGESTION_CONTROL_BLOCK + Z_PRIORITY_DATA` — §9.6 wire-14/18 cannot recover from a silent drop because there is no resend protocol on the parent/child staging queues, and explicit options keep a future C-ABI default flip from silently downgrading reliability. Per-direction key-expressions assemble at construction via `keyExprP2C(parent, child) → "sce/scxml_invoke/p2c/<parent>/<child>"` and `keyExprC2P(child, parent) → "sce/scxml_invoke/c2p/<child>/<parent>"`; pattern discrimination remains on `MeshEnvelope::pattern` in the receive callback (parent inline `dispatchToSession`, worker mutex-guarded staging — same shape as the someip §9.6 / custom_tcp §9.6 inbound paths). A Rust mirror (`sce-build/crates/emit/src/mesh/transport/zenoh.rs`) pins the prefix and key-derivation through unit tests so a future drift in either side trips `cargo test -p sce-build --lib` before the C++ side rebuilds. The codegen template emits one `std::optional<ScxmlInvokeEndpoint>` member per §9.6 zenoh peer (optional because `zenoh_session_` is created in `init()`, not the ctor — the endpoint stores a reference); `init()` emplaces each endpoint inside the same `try { … } catch (zenoh::ZException&)` block that opens the session, installs receive handlers, and `start()` declares the Publisher + Subscriber, so any declare failure surfaces as `init()` returning false the same way `<send>`-target zenoh publishers already do (template L2456+ §10.10 outbound buffer pattern). Validator `validate_scxml_invoke_transport` accepts `zenoh_keyexpr` as a fifth arm before the catch-all `TransportUnwired`; the previously-zenoh-rejection regression test re-points to `dds` as the next structurally-capable-but-unwired transport. The single-process fixture `mesh_zenoh_scxml_invoke_roundtrip` (single-ECU two-machines deployment, peer mesh anchored on a relay session that listens at the address both routers dial via `transports.zenoh_keyexpr.connect:`) proves the full wire-14 → wire-15 → wire-18 round-trip; convergence uses the existing `wait_for_peer_ready` liveliness pattern from `mesh_zenoh_runtime` plus a 200 ms subscriber-propagation settle matching `test_mesh_zenoh_eventgroup_engine_driven`'s precedent. **Shared `zenoh_session_` is textbook, not incrementalism**: three forces motivate it. (1) No §13 OEM boundary on the Zenoh side — `vsomeip.json applications[*]` is OEM-owned territory; Zenoh has no equivalent OEM-allocated identifier whose registration must stay outside SCE-named spaces, so the SCE-reserved §9.6 namespace is carved out via key-expression prefix (`sce/scxml_invoke/`) rather than session identity. (2) No 256-ID hashing or service_id collision domain — SOME/IP's `serviceIdForMachine` FNV-low-byte mapping (since replaced by the RFC F.X-1 counter allocator) required a dedicated application to keep its then-256-machine boundary observable on its own routing tuple; Zenoh routes by full key-expression with no analogous bounded namespace, so collision validation is moot at this layer. (3) Failure isolation — a §9.6 peer disconnect surfaces on the same Zenoh runtime callback thread as `<send>` traffic; sharing the session matches the existing `zenoh_subscribers_` map that already dispatches on the same callback thread without per-pattern isolation. Two-process cross-device zenoh (paired with the corresponding someip 2-process landing) is queued as a Session 5b candidate, mirroring the custom_tcp Session 3 Stage B pattern; the existing `mesh_session_f_crossdev_*` orchestrator handles the boundary case once a fixture demands it.

**Two-host scxml-invoke fixtures — SOME/IP + Zenoh (Session 5b of §9.6 cross-device rollout, 2026-04-25)**: the queued Session 5b candidate from L1405 lands here. Two new fixtures (`mesh_someip_scxml_invoke_crossdev`, `mesh_zenoh_scxml_invoke_crossdev`) drive the full wire-14 → wire-15 → wire-18 round-trip across distinct Linux network namespaces wired by a veth pair, so the §9.6 lifecycle traverses a real network stack — multicast SD for SOME/IP, peer-mesh TCP for Zenoh — that loopback alone cannot reproduce. The boundary infrastructure (`run_two_host_fixture.sh` + `tests/cmake/two_host_test.cmake`'s `sce_register_two_host_mesh_test()`; at first also a root-only `setup_crossdev_netns.sh` + `cleanup_crossdev_netns.sh`, retired when the orchestrator began making its namespaces itself, see §16.8 Two-host harness) mirrors the tc8-harness `mock_dut/env/setup-netns.sh` precedent — parent runs in its network namespace at 172.16.10.1, worker in its own at 172.16.10.2, `224.0.0.0/4` multicast route lets vsomeip's SD reach the peer over veth (without it the routing manager would flip into a "no peers" state on first sendto). The orchestrator is a sister to `run_two_process_fixture.sh`: same worker-first stderr `LISTEN_READY` barrier, plus a 500 ms `SCE_TWO_HOST_SETTLE_MS` window before launching the parent so SD multicast / Zenoh subscriber declarations have time to converge before wire-14 fires. **Both transports diverge from their 1-process variants on three axes**: (1) **SD enable** — Session 4b's `vsomeip_scxml_invoke.json` keeps `service-discovery.enable: false` because both apps share one in-process routing manager; Session 5b's `vsomeip_scxml_invoke_crossdev_{parent,worker}.json` flip it to `true` and pin `multicast: 224.244.224.245 / port: 30490 / protocol: udp` so the two routing managers find each other through SD multicast over the wire — the textbook two-ECU pattern. (2) **Routing manager identity** — each side runs its own RM in its own netns with distinct `network` field (`sce_scxml_invoke_someip_crossdev_{parent,worker}`) so the per-network UNIX socket paths under /tmp do not collide on the shared filesystem; vsomeip applications and routing IDs follow the same prefix split. (3) **Topology** — Zenoh's `deploy_scxml_invoke_zenoh_crossdev.yaml` puts `transports.zenoh_keyexpr.listen: tcp/172.16.10.1:17449` on the parent ECU and `transports.zenoh_keyexpr.connect: tcp/172.16.10.1:17449` on the worker ECU, so the parent's own listen socket is the rendezvous (no third relay process); Zenoh's connect-retry on the worker side handles the worker-comes-up-first race that the orchestrator's launch order forces. **Per-binary VSOMEIP_CONFIGURATION** is baked into the SOME/IP test binaries via CMake `target_compile_definitions(... VSOMEIP_CONFIG_PATH=...)` and `setenv()` in `main()` before `TransportRouter::init()`, because ctest's `ENVIRONMENT` test property cannot vary by side and the two halves need distinct vsomeip.json files; this preserves single-source-of-truth ownership inside each binary. **Both parent test drivers sleep 500 ms after `init()` before `initialize()`** — the orchestrator's settle covers worker→parent direction (worker has been advertising for 500 ms before parent launch) but the parent→worker SD/peer-mesh discovery still needs a window after parent's RM comes up before wire-14 has a routing target; the same 500 ms post-init pattern the 1-process Session 4b roundtrip uses for both directions. Fixtures are gated on the CMake option `SCE_ENABLE_NETNS_TESTS=ON` (default OFF; the main tree's gate configure turns it on) and registered with `SKIP_RETURN_CODE 77`, which the orchestrator exits only on a machine that cannot make a user namespace. The custom_tcp fixture (Session 3 Stage B at L1399) intentionally stays on loopback because TCP works over `127.0.0.1` without multicast or distinct routing tables; the two cross-device tiers (loopback custom_tcp / netns someip + zenoh) reflect what each transport's discovery mechanism requires, not arbitrary fragmentation. **Live netns evidence pinned 2026-04-25**: `ctest -R mesh_(someip|zenoh)_scxml_invoke_crossdev` = 2/2 PASS first run (someip 3.57 s, zenoh 3.17 s) and `--repeat-until-fail 5` = 10/10 PASS no flake against the sce-mesh-parent / sce-mesh-worker veth-paired netns from `setup_crossdev_netns.sh`; full `ctest -R ^mesh` widens to 88/88 PASS (86 same-device + 2 netns) when `SCE_ENABLE_NETNS_TESTS=ON`. The orchestrator then self-elevated through a narrow sudoers entry; it now needs no privilege at all (§16.8 Two-host harness).

**Two-host donedata matrix — SOME/IP + Zenoh (Session 5c of §9.6 cross-device rollout, 2026-04-25)**: the deferred Session 5c candidate from Session 5b's trailing "donedata matrix coverage (3 shapes × 2 transports = 6 fixtures) deferred as Session 5c if needed" lands here. Two new fixtures (`mesh_someip_session_f_crossdev_donedata`, `mesh_zenoh_session_f_crossdev_donedata`) extend the Session 5b two-host transport-axis pattern from trivial-final lifecycle to all three `<donedata>` shapes — `<param>`, primitive `<content expr>`, nested object/array/integer — over SOME/IP-SD multicast and Zenoh peer-mesh respectively. **SCXML reuse seals the transport-axis abstraction proof on live evidence**: `parent_session_f_donedata.scxml` + `worker_session_f_donedata_{param,content,nested}.scxml` (originally authored for the same-device shm `mesh_session_f_donedata` and reused verbatim by the Session 3 custom_tcp `mesh_session_f_crossdev_donedata`) are reused byte-for-byte by the two new fixtures — only `deploy_session_f_donedata_{someip,zenoh}_crossdev.yaml` and the per-side vsomeip.json change. Three transports (custom_tcp + zenoh + someip) now run identical SCXML against identical donedata conds, so transport divergence is invisible at the SCXML layer in live wire evidence, not just in design. **SOME/IP side surfaces a new shape — multi-application RM-client multiplexing live across netns**: the worker process hosts THREE vsomeip applications (one per worker machine, codegen-derived `<machine>_scxml_invoke` names — `worker_session_f_donedata_content_scxml_invoke` becomes the routing-manager owner since it is alphabetically-middle, with `_param` and `_nested` running as RM-clients against it). This is the first SCE fixture exercising live multi-app RM-client coexistence across netns; if vsomeip mishandled RM-client multiplexing the regression would surface here on the wire. Service IDs are FNV-1a hashes per machine | 0x8100 — parent 0x81f4 / port 30599, worker param 0x8128 / 30586, content 0x81ec / 30587, nested 0x8120 / 30588 — all distinct from Session 5b lifecycle's 30556/30568, so /tmp socket churn between the two fixtures under parallel ctest does not cross-contaminate. Under the RFC F.X-1 allocator this 4-machine name set cannot collide at all — the counter assigns distinct slots by construction — so the fixture needs no collision precondition; `validate_someip_scxml_invoke_service_ids` still guards it against overflow and author-pin conflicts. **Zenoh side reuses Session 5b's listen/connect topology** with parent on `transports.zenoh_keyexpr.listen: tcp/172.16.10.1:17450` and worker on `connect: tcp/172.16.10.1:17450`; port 17450 (vs. Session 5b's 17449) keeps the two fixtures parallel-safe under ctest -j via a new `RESOURCE_LOCK zenoh_invoke_crossdev_donedata_port_17450`. **RESOURCE_LOCK on the SOME/IP side is shared with Session 5b** (`sce_mesh_someip_crossdev_netns`) — distinct /tmp UNIX socket paths via the per-network field keep state isolation, but the SD multicast group `224.244.224.245:30490` is shared by netns design; parallel ctest -j of 5b + 5c cross-pollutes their SD Offer/Find traffic so neither parent's RM converges within its 20 s deadline. Distinct lock names had this exact symptom in initial validation; sharing the lock serialised them at the ctest level while every fixture ran in the same two named namespaces. Since each run makes namespaces of its own (§16.8 Two-host harness), no two runs share a multicast domain, and the shared lock and the Zenoh port locks are gone. **Coverage scope is decoded `_event.data` semantics, not byte-identical wire** — matches the Session 3 custom_tcp donedata paragraph (L1399): CBOR + length-prefix framing diverges by transport, so equivalence is verified at the parent's three sequential SCXML conds (`_event.data.result == 42`, `_event.data == 'hello_content'`, nested object/array/integer probe). **Live netns evidence pinned 2026-04-25**: `ctest -R mesh_(someip|zenoh)_session_f_crossdev_donedata` = 2/2 PASS first run (someip 3.59 s, zenoh 5.02 s) and `--repeat-until-fail 5` = 10/10 PASS no flake against the same sce-mesh-parent / sce-mesh-worker veth-paired netns from Session 5b; full `ctest -R ^mesh` widens to 88/88 PASS (84 same-device + 4 netns fixtures = 5b lifecycle pair + 5c donedata pair) when `SCE_ENABLE_NETNS_TESTS=ON`. **Engineering honesty on the matrix shape**: Session 3 custom_tcp had already pinned the 3-shape donedata payload axis on a real wire; Session 5b had pinned the 2-transport two-host lifecycle axis. The 2 × 3 = 6-fixture matrix is closed by 2 packed fixtures (each running all 3 shapes sequentially), so 5c's marginal value over the two earlier landings is defence-in-depth confirmation that the transport-axis abstraction survives when all three donedata shapes traverse a multicast/peer-mesh stack — plus the genuinely new evidence on multi-app RM-client multiplexing and the 4c validator's first multi-machine live consumer (`feedback_yagni_vs_engineering_avoidance.md`: confirm-deferral made explicit, not implicit).

**Abstraction triggers (§9.6 cross-device rollout, governance notes).** Three candidate abstractions were considered and explicitly deferred or rejected so follow-on transport landings do not re-litigate the decisions: (a) **Runtime channel concept / adapter** — rejected. Wrapping shm + custom_tcp + someip + zenoh in a common `ScxmlInvokeChannelLike` concept would force a single receive model (polling or callback) on all transports, but the receive models are inherently divergent (shm = polling, tcp/someip/zenoh = callback) and the unification would discard each transport's native latency characteristic. C++ duck typing on `.send(env) -> bool` is enough at send sites; receive paths fork per-transport by design. (b) **Per-transport codegen module split** — **landed in Session 4** (see L1401); Session 4b (L1402) populated `transport::someip` with the wire-14/18 runtime mirror of `SomeipScxmlInvokeEndpoint.h`; Session 5 (L1404) populated `transport::zenoh` with the key-expression mirror of `ZenohScxmlInvokeEndpoint.h`. `sce_build/src/mesh/transport/{shm,custom_tcp,someip,zenoh}.rs` modules now exist and `resolve_connect_endpoint` lives in `transport::custom_tcp` — the four-transport split is complete, and any further transport (dds / can / future) plugs in as a fifth sibling without disturbing the four already-landed shapes. (c) **Unified `TransportConfig` schema** — deferred. custom_tcp's `listen: "host:port"` fits today's `Option<String>` shape; someip's `service_id / instance_id / method_id` triple and zenoh's `KeyExpr` don't. Introduce a common config trait when the someip codegen landing surfaces the structural diff, not before.

#### 9.6.1 Session establishment

```
Parent P on device D_P                  Child template resolved on device D_C
  |                                       |
  |-- InvokeStart { invoke_id,            |
  |                 type="scxml",         |
  |                 src="#motor",         |
  |                 params, content,      |
  |                 namelist_snapshot } ->|
  |                                       |-- instantiate new child session C
  |                                       |   init datamodel from params + content + namelist
  |                                       |   child session id = "<P.machine>:<invoke_id>"
  |                                       |
  |<-- InvokeStarted { invoke_id,         |   (success) parent stashes child endpoint
  |                    session_id } ------|
  |                                       |
  |<-- ChildEvent { invoke_id,            |   (repeated — every child <send target="#_parent">
  |                 event_name,           |    AND every event raised inside child)
  |                 data, sendid,         |
  |                 origintype } ---------|
  |                                       |
  | (parent: parent executes <finalize>   |
  |  on the transition triggered by       |
  |  the child event, if the transition   |
  |  is in the invoking state and a       |
  |  <finalize> is declared on the        |
  |  <invoke>)                            |
  |                                       |
  |-- ParentEvent { invoke_id,            |-- child external queue receives event
  |                 event_name, data,     |   (fired by autoforward="true" OR explicit
  |                 sendid } ------------>|    <send target="#_invoke_<id>">)
  |                                       |
  |<-- Done { invoke_id,                  |   child reached <final>
  |           donedata } -----------------|
  |                                       |
  |-- Cancel { invoke_id } -------------->| (parent exits invoking state or explicit <cancel>)
  |                                       |-- child terminated, child final events discarded
```

#### 9.6.2 Envelope extensions for full remote invoke

Additional wire-stable pattern values (reserved in §13 CBOR key map):

| Pattern | Wire value | Direction | Envelope content |
|---|---|---|---|
| `InvokeStart` | 14 | Parent → Child | `invoke_id` (correlation UUID v7), `subject`=compile-time invoke id, `reply_to`=the invoking session's endpoint, `data`=CBOR map `{src, params, content, namelist, autoforward}` |
| `InvokeStarted` | 15 | Child → Parent | `invoke_id`, `subject`=compile-time invoke id, `child_session_id` (CBOR key 18, the child session's id), `reply_to`=the child session's endpoint |
| `ChildEvent` | 16 | Child → Parent | `invoke_id`, `subject`=sendid, `child_session_id`, `reply_to`=the child session's endpoint, `type`=event name, `data`=payload, codec tag |
| `ParentEvent` | 17 | Parent → Child | `subject`=compile-time invoke id, `reply_to`=the sendid of the event it forwards (when that event has one), `type`=event name, `data`=payload |
| `InvokeDone` | 18 | Child → Parent | `invoke_id`, `subject`=compile-time invoke id, `child_session_id`, `data`=donedata payload |
| `InvokeCancel` | 19 | Parent → Child | `invoke_id` omitted on cancel; `subject`=compile-time invoke id, empty `data` |
| `InvokeError` | 20 | Child → Parent or Parent → Child | `invoke_id`, `subject`=compile-time invoke id, `rpc_status`, `rpc_error_message` |

**`reply_to` on the invoke patterns.** A session endpoint is `mesh://<device>/<machine>/<session id>`, each segment percent-encoded (`common/MeshEndpoint.h`). The worker writes the child session's endpoint once, when wire-14 brings the child up, from what only it knows: its device, its machine, and the session id. It writes that endpoint in `reply_to` on wire 15 and on every wire 16. The parent names it as the `_event.origin` of the child's events, with the SCXML Event I/O Processor as `_event.origintype`, so a `<send>` of that type to it reaches the child (§9.6.3, docs/adr/0090). The parent's own endpoint rides in `reply_to` on wire 14, and the child names it as the origin of the events its parent sends it. An endpoint that does not have the session shape (three non-empty segments) is not used: the event then takes the address of the sending machine, `mesh://<machine>`. On wire 17 `reply_to` holds no address. It holds the sendid of the event the parent forwards, because wire 17 has no other slot for it (§9.6.5). Wires 18, 19 and 20 carry no `reply_to`.

**`child_session_id` is a session id.** The worker forms it from wire 14 as `<parent machine>:<invoke id>`, where the parent machine is the envelope's `source` and the invoke id is its `subject`. It is the `sender` of every event the child sends its parent, and `<finalize>` and autoforward match the child by it. A session id must be an XML Nmtoken (docs/adr/0090), because every saved-state reader refuses a stored `sender` that is not one. So neither side admits one that is not:
- a worker that would form a non-Nmtoken id brings no child up and reports the failure as wire 20 followed by wire 18, as for any failed bring-up (§9.3);
- a parent drops a wire 15 or wire 16 whose `child_session_id` is missing or not an Nmtoken.

Wire values 10-13 remain reserved for Stream patterns (§13 Phase 4); 14-20 are assigned to the full remote invoke lifecycle (Session F) and all seven are active as of this landing; 21 is `ParallelRegionDone` (Session E2); 22 is `DurableReceipt` (§10.11, ADR 0045). Future additions must use unused integers (23+). **No wire value may ever be reused or overloaded — see §13 "Adding a variant requires a new wire value, never reuse."**

**Codegen-shape exclusivity.** A machine registered in `deploy.yaml` as a remote invoke peer (i.e. at least one sibling machine's SCXML contains `<invoke type="scxml" src="#<this>">`) MUST NOT simultaneously appear as a local-path `<invoke type="scxml" src="<this>.scxml">` target elsewhere in the same deployment. The mesh peer shape is default-constructible so `ChildSessionAdapter<Engine>` can own the child engine, while the local-path shape carries a `ParentStateMachine` template parameter and a `parent_` pointer threaded through the ctor for direct enum-based parent notification; the two shapes are structurally incompatible on a single generated SM class. Violations are rejected at build time with `mesh/deploy-scxml-invoke-target-conflict` (`DeployError::ScxmlInvokeTargetConflict`). Fix by flipping the local-path invoker to the `#<peer>` mesh shape, or by removing the machine from the deploy topology so it ceases to be a mesh peer.

#### 9.6.3 `_event` field wiring (W3C §5.10.1 compliance)

When a child event arrives at the parent as `ChildEvent`:

| Standard `_event` field | Wiring source |
|---|---|
| `_event.name` | envelope `type` |
| `_event.type` | `"external"` (per §5.10.1, all invoke-sourced events are external) |
| `_event.sendid` | envelope `subject` (child's sendid, transparent) |
| `_event.origin` | child session endpoint URI: `mesh://<child_device>/<child_machine>/<child_session_id>` |
| `_event.origintype` | `"http://www.w3.org/TR/scxml/#SCXMLEventProcessor"` (standard; remote transport transparent per §6.2) |
| `_event.invokeid` | envelope `invoke_id` (UUID v7 as RFC 4122 canonical text) |
| `_event.data` | deserialized payload according to envelope `datacontenttype` |

The reverse applies to `ParentEvent` arriving at the child: `_event.origin` points at the parent endpoint, `_event.invokeid` is the same UUID v7, and `_event.type = "external"`.

#### 9.6.4 `<finalize>` semantics preserved

Per W3C §6.5, `<finalize>` executes **in the context of the invoking state**, **before** the transition triggered by the child event fires, and modifies the parent's datamodel. Remote invoke preserves this ordering:

1. `ChildEvent` arrives at parent's transport layer.
2. Mesh runtime enqueues the event into the parent's external event queue at macrostep boundary.
3. During the parent's next macrostep, the event is selected.
4. The runtime identifies the `<invoke id="X">` matching `_event.invokeid`.
5. If the parent is still in the invoking state and `<invoke>` has a `<finalize>` child, the runtime executes `<finalize>` **before** evaluating transition selection for this event. The `<finalize>` body may read `_event.data` and write to the parent datamodel.
6. Transition selection proceeds normally; any transition whose `event` matches may fire.

If the parent has already exited the invoking state when the event arrives (step 4 fails), the event is **discarded silently** per W3C §6.4.3 (finalize not executed, transition not considered). Late events for terminated sessions do not re-activate the invoking state.

#### 9.6.5 `autoforward="true"` semantics

Per W3C §6.4.2, `autoforward="true"` causes the parent to forward every external event in its queue to the invoked child. In remote invoke:

- Parent runtime observes each external event selected during macrostep.
- For each active `<invoke autoforward="true">`, runtime emits `ParentEvent` envelope to the child with `invoke_id` matching the invoke and the event copied verbatim.
- `ParentEvent` delivery preserves per-sender FIFO ordering (Transport Contract §10.1).
- Foreword is **at-most-once-per-parent-event**; if the parent's own transition consumes the event before autoforward emits, forward is still emitted (per §6.4.2 — autoforward is orthogonal to parent's own handling).

Runtime cost: each autoforwarded event adds one envelope emission. Transport Contract reliability/ordering apply. `autoforward` with an unreliable transport is explicitly permitted but the author should expect occasional forward loss (same contract as any mesh `<send>`).

#### 9.6.6 Inline `<content>` and child SCXML precompilation

Per W3C §6.4, `<invoke>` may carry the child machine's SCXML inline via `<content>`:

```xml
<invoke type="scxml" id="worker">
  <content>
    <scxml>
      <state id="s">
        ...
      </state>
    </scxml>
  </content>
</invoke>
```

**Problem**: remote invoke requires the target device to have executable code for the child. Shipping SCXML text at runtime requires a remote interpreter and violates "build-time resolution" (§1 Core Principle).

**Resolution**: at build time, `sce-build` scans every `<invoke type="scxml">` with inline `<content>` and **captures the inner `<scxml>` document as a structured submodel on the parent invoke**. The captured machine is treated exactly like a named peer:

1. Build tool synthesizes a stable machine name: `<parent_machine_id>__sce_synth_invoke__<invoke_id>`. The `__sce_synth_invoke__` infix is reserved: `sce-build` **rejects any author-declared machine id containing this infix** with a build error, so name collisions with synthesized machines are structurally impossible. If a collision is nonetheless detected (e.g., two invokes sharing the same id under the same parent — which is already a W3C violation), `sce-build` fails with:
   ```
   error: synthesized machine name '<parent>__sce_synth_invoke__<invoke_id>' collides with
          another machine. Causes: duplicate <invoke id> under the same parent, or author
          machine id using the reserved '__sce_synth_invoke__' infix.
   ```
2. The inline content is **parsed in-memory** into `ScxmlInvokeInfo::inline_child` on the parent invoke; the `<invoke>` is rewritten in-memory to `src="#<parent>__sce_synth_invoke__<invoke_id>"` (content field dropped). **No disk side-effect**: the synthesized machine's `.scxml` file does NOT materialise next to the parent on disk — earlier SCE versions wrote a sibling `<parent>__sce_synth_invoke__<invoke_id>.scxml` file during parse, but that polluted tracked fixture directories whenever a downstream caller ran `sce-codegen generate -o <somewhere-else>`. The naming convention applies to the **name** only, not to a file location; codegen emit is the single point of disk materialization (the `_sm.*` artefacts land in `-o`, no intermediate `.scxml` step). Where the child was written is named by its parent: every file generated for it carries `// From: <parent document>#<invoke id>` (ids joined by `/` at depth), and every sourcemap symbol of it names the parent document, the rows the author wrote there, and the same invoke path (`scxml_invoke_path`); the `.scxml` a run writes into `-o` for a later step is never named as its source, and none is committed.
3. The synthesized machine is placed into the same partition as the parent by default. `deploy.yaml` `partitions:` may explicitly reassign it to a different partition (enabling distributed inline invoke).
4. AOT codegen produces a state machine class for the synthesized machine identical to named peers. Every route that writes the parent writes each synthesized machine at every depth (a synthesized machine's own inline `<content>` included) alongside the parent's in the caller-supplied output directory, in the parent's package, with whatever its own declarations add beside it (a transition table or function bound to the run's digest): `sce-codegen generate`, `orchestrate` (which lists each in its manifest, and refuses a set in which another document writes a synthesized machine's file), the W3C unified path, and the library entry points that compile a document. All of them prepare the synthesized machine through one library operation, `sce_build::carried_children`, so it is the same machine whichever route wrote it; `check` renders it as `generate` would and writes nothing.

Peer enumeration for the synthesized machine follows the reserved infix. The parser rewrites inline `<content>` to `src="#<synth>"` **only in the in-memory model** — both the parent's on-disk SCXML (still carrying inline `<content>` with no `src=` attribute) and the synthesized child (now living as an in-memory submodel on the parent invoke, no sibling file on disk) leave the sibling-file regex that resolves `scxml_remote_inbound_peers` for named peers with nothing to observe. `sce-build` closes this by inverting the `__sce_synth_invoke__` infix: when `resolved_name` matches the infix and the extracted parent id is a declared topology machine with a distinct partition per rule 3, the parent is added to the synthesized machine's inbound peer list. Same-partition synthesized machines stay off the mesh inbound set (per rule 3 default) and the local child-session shape is preserved.

At runtime, the rewritten `<invoke src="#<parent>__sce_synth_invoke__<invoke_id>">` resolves through the normal remote invoke path. The author's intent ("inline content") is preserved — the child is semantically the inline SCXML — but the execution path is the same as named-peer invoke.

Deploy.yaml override example:
```yaml
partitions:
  worker_off_device:
    machines: [brake]
    contains:
      invokes: ["brake__sce_synth_invoke__worker"]   # synthesized from inline <content>
```

Cross-partition execution of a rule-3 override is pinned end-to-end by
`mesh_synth_invoke_override_e2e` (see §16.9 F exit criterion #4) — the
parent's inline `<content>` is materialised as a distinct synth
machine, deploy.yaml places the synth on a different partition, and
the §9.6.2 wire-14/15/18 round-trip drives `done.invoke.<id>` on the
parent identically to the author-declared peer case.

#### 9.6.7 Foreign processor compatibility

A W3C SCXML 1.0 processor that does not understand SCE Mesh's distribution layer will still execute `<invoke type="scxml">` — it will create a **local** child session in the same process. For SCXML documents intended for dual deployment (local-only test + distributed production), this is graceful: the document runs as a self-contained monolith under a foreign processor, and distributes only when loaded via `sce-build` with a matching `deploy.yaml`. No source modification needed.

---

## 10. Event Ordering and Concurrency

### 10.1 Ordering Guarantees

W3C SCXML guarantees within a single instance: internal events are processed before external events. SCE Mesh extends this to distributed events:

| Guarantee | Scope | Provided by |
|-----------|-------|-------------|
| Internal before external | Single instance | W3C SCXML RTC model (unchanged) |
| FIFO per source | Same source, same transport | Transport implementation |
| FIFO per source, cross-transport | Same source, different transports | **Not guaranteed** |
| Total ordering across sources | Multiple sources | **Not guaranteed** |
| Causal ordering across sources, each change once | Every member of a causal group (`delivery: causal`) | Mesh core (§10.12) |

**Per-source FIFO** means: if Device A sends event1 then event2 to Device B over the same transport, Device B receives event1 before event2. This is a natural property of TCP-based transports (SOME/IP, gRPC) and can be enforced on UDP via sequence numbers.

**Cross-transport ordering is not guaranteed**: if Device A sends event1 via SOME/IP and event2 via CAN to Device B, arrival order depends on transport latency. SCXML authors must not depend on cross-transport ordering.

Causal ordering is the Mesh core's on a binding that asks for it: under `delivery: causal` (§10.12) every member of the group receives each change exactly once, and only after every change its sender had delivered when it sent it, whichever sources they came from. The guarantee is per route: across two routes, or two transports, nothing orders one change after another, so a document that needs causality across them keeps the changes on one causal route.

### 10.2 Backpressure and Flow Control

When a state machine cannot process events fast enough:

| Scheduler Mode | Queue Full Behavior | Rationale |
|----------------|-------------------|-----------|
| TICK_BASED (Game) | Drop oldest events, keep newest | Games need current state, stale events are harmful |
| TICK_BASED (RT) | `error.communication` to sender | Safety-critical: sender must know receiver is overloaded |
| EVENT_DRIVEN | Configurable: drop / block / error | Depends on deployment requirements |

Queue overflow policies are configured per-scheduler:

```cpp
RealTimeScheduler{
    .cycle_ms = 1,
    .overflow_policy = SCE::Mesh::OverflowPolicy::ERROR,  // signal to sender
    .max_queue_depth = 64
};

GameLoopScheduler{
    .tick_rate = 60,
    .overflow_policy = SCE::Mesh::OverflowPolicy::DROP_OLDEST,
    .max_queue_depth = 1024
};
```

### 10.3 Thread Safety Model

A single state machine instance is **single-threaded at the processing level**. The runtime enforces this:

```
Multiple transports may deliver events concurrently
    |
    v
EventRouter serializes all incoming events into instance's event queue
(lock-free MPSC queue: Multiple Producer, Single Consumer)
    |
    v
Scheduler dispatches from queue to instance — one event at a time
(W3C RTC guarantee: no concurrent processing within one instance)
```

For batch schedulers (Game, RT), the runtime distributes **different instances** across worker threads. Each instance is owned by exactly one worker per tick — no shared mutable state between instances.

```
Tick N:
  Worker 0: [instance 0, instance 4, instance 8, ...]
  Worker 1: [instance 1, instance 5, instance 9, ...]
  Worker 2: [instance 2, instance 6, instance 10, ...]
  Worker 3: [instance 3, instance 7, instance 11, ...]

  No two workers touch the same instance in the same tick.
```

If Instance A generates an event for Instance B during tick N, the event is always delivered at tick **N+1**, regardless of whether Instance B has already been processed in tick N. This rule is absolute:

- **Deterministic**: result does not depend on instance processing order within a tick
- **Simple to implement**: double-buffered event queues — tick N reads from buffer A, writes to buffer B; tick N+1 swaps
- **W3C consistent**: W3C SCXML requires external events to be processed in the "next stable configuration" after the current macrostep. In tick-based scheduling, the tick boundary is the macrostep boundary — delivering at tick N+1 satisfies this requirement

### 10.4 Transport Contract

A transport is **conformant** for distributed W3C SCXML 1.0 execution iff it provides:

| Property | Rationale (W3C clause) | Canonical provider |
|---|---|---|
| **Per-sender FIFO ordering** | §3.13 external event queue is FIFO; each sender is a single queue from the receiver's perspective | TCP stream, SOME/IP-TCP, DDS reliable, Zenoh reliable, gRPC |
| **At-least-once delivery** | §5.10 no loss permitted — W3C assumes successful receipt or an `error.communication` event | TCP, DDS reliable, application ACK on unreliable transport |
| **Duplicate tolerance** | §5.10 does not forbid duplicates but the runtime must suppress them (dedup at mesh layer; §10.5) | envelope id (UUID v7) |
| **Fault signal emission** | §3.2 `error.communication` is raised on transport failure; transport must surface disconnection | all transports (native or wrapper) |

A transport meeting all four is **conformance-complete**. Missing any property makes the transport **conformance-degraded**, and deploy.yaml must flag it (schema below; **not parsed today** — see the enforcement note after it):

```yaml
topology:
  game_server:
    transports:
      udp_fast:
        kind: udp
        conformance: degraded      # opt-in explicit declaration
        degraded_aspects: [ordering, delivery]
```

The rule: a binding must not use a degraded transport unless that transport carries the explicit `conformance: degraded` declaration, so conformance is never lost by accident. **It is not enforced yet.** Every in-tree transport is conformance-complete, so there is nothing to reject; the `conformance:` key is unparsed today, and the check lands with the first degraded transport together with the `degraded_aspects` registry field (§10.4.1, best-effort transports).

**Reference implementations in-tree**:
- `local`, `shm`, `someip` (TCP mode), `zenoh_keyexpr` (reliable mode): conformance-complete.
- `custom_tcp` (Session E2 CI reference): conformance-complete, zero external deps.
- `udp` (planned): conformance-degraded by default; opt-in sequence-id wrapper can lift to complete.

#### 10.4.1 Transport Lifecycle Invariants

Every transport implementation must honour the following lifecycle phases. The generated `TransportRouter` orchestrates these phases — transport authors provide the per-phase implementations.

```
 ┌──────────┐    init()    ┌───────────┐   connect()  ┌──────────┐
 │ Created  │ ──────────▶  │ Ready     │ ──────────▶  │ Active   │
 └──────────┘              └───────────┘              └──────────┘
                                │                        │    ▲
                                │ shutdown()             │    │ reconnect()
                                ▼                        │    │
                           ┌───────────┐   disconnect() │    │
                           │ Shutdown  │ ◀──────────────┘    │
                           └───────────┘                     │
                                                     ┌──────────────┐
                                                     │ Disconnected │
                                                     └──────────────┘
```

| Phase | Invariant |
|---|---|
| **Created → Ready** (`init()`) | Transport allocates resources (session handle, file descriptor, SHM segment). No I/O occurs. Errors are configuration errors, not network errors. |
| **Ready → Active** (`connect()`) | Transport establishes network presence (TCP connect, SOME/IP offer, Zenoh open). Blocking is permitted for session-shared transports; per-target transports may defer connection to first `send()`. |
| **Active → Active** (`send(envelope)` / `receive()`) | The four conformance properties (§10.4) apply. `send` returns success or an error that triggers `error.communication`. `receive` delivers envelopes to the engine's external queue via callback. |
| **Active → Disconnected** (transport fault) | Transport detects loss (TCP RST, SOME/IP availability change, Zenoh disconnect). Must emit `error.communication` with `reason: TRANSPORT_UNAVAILABLE` (§16.7). Enqueued-but-unsent envelopes are failed individually with `reason: SEND_FAILED`. |
| **Disconnected → Active** (`reconnect()`) | Transparent to SCXML author. Pending RPC correlation entries survive reconnection; the deadline timer (§10.8) is unaffected by transport-layer reconnect. A successful reconnect does NOT raise an event. |
| **Active/Disconnected → Shutdown** (`shutdown()`) | Transport releases resources. Outstanding RPC entries are cancelled with `reason: INVOKE_CHILD_LOST`. The mesh runtime calls `shutdown()` exactly once per engine lifetime; double-shutdown is a programming error. |

**Best-effort transports** (`conformance: degraded`) relax the `send → error.communication` guarantee: `send` may return success for a payload that is silently dropped. The `Disconnected` state may never be entered if the transport has no connection concept (UDP). Declaring these relaxations needs a `degraded_aspects` registry field, which does not exist: every in-tree transport is conformance-complete, so the field would be read by nothing. It lands with the first degraded transport, alongside the `conformance: degraded` deploy.yaml schema that is likewise unparsed today.

#### 10.4.2 Transport Descriptor Interface

`sce-build` reads transport metadata from the single registry (`mesh::transport`). Each transport entry declares:

| Field | Type | Purpose |
|---|---|---|
| `served_by` | `CppTemplate(TransportShape) \| HostCore` | Which Mesh core carries the transport. `CppTemplate` is an arm of the generated C++ `TransportRouter`, and its `TransportShape` is that arm's layout (per-target field vs device-shared session). `HostCore` is a host-level core (§18, §19) that is one library for every transport it speaks; the build emits only the machine's peer table for it, so there is no layout to carry. Each mesh emitter refuses a transport the other core serves (`mesh/codegen-unsupported-transport`, whose candidates are the transports the asking core does carry). |
| `capabilities` | `[TransportCapability]` | Supported communication patterns. Build-time validation rejects pattern/transport mismatches (§8.2). |
| `implemented` | `bool` | The core named by `served_by` carries it yet. `false` → build error at codegen stage (not deferred to C++ `#error`). |
| `required_binding_fields` | `[&str]` | deploy.yaml fields that must be present. `[]` for transports with no binding-level config (local, shm). |
| `optional_binding_fields` | `[&str]` | deploy.yaml keys the transport *may* carry — transport-native tunables that reach codegen through the binding's flattened catch-all rather than a typed field. With `required_binding_fields` this is the closed set: a binding key outside it is a parse-time reject (`mesh/deploy-unknown-binding-field`, §14.4), because a key nothing reads is indistinguishable from one that took effect. |
| `supplies_dedup` | `bool` | Transport suppresses envelope duplicates itself. When every transport on a receiver sets it, codegen omits the `DedupRouter` member (§10.5). |
| `supplies_ordering` | `bool` | Transport preserves per-sender envelope order, so the §10.6 ordering buffer is unnecessary. |
| `ordering_representable` | `bool` | Transport can carry a sequence number at all; `false` makes a binding that declares `ordering: required` a topology reject. |
| `pool_shape` | `None \| Open \| Bounded` | Whether the native routing layer can substitute a runtime value into a binding address, and whether the member set must be declared up front (§14.4). Deliberately **not** a `supports_pool: bool`: those are different questions and the second is author-visible — it decides whether a member list is required alongside the placeholder. `Open` where the routing layer resolves any runtime value per message (Zenoh); `Bounded` where each member has to be registered before first use, whether because the middleware's wildcard is not one (SOME/IP `ANY_INSTANCE`) or because a just-created writer has not finished discovery and drops its first sample (DDS). Collapsing the two is what forced the validator to ask `transport == "someip"` — a policy about a transport's discovery model, written at the validation site instead of at the registry that knows it. |
| `pool_member_carrier` | `None \| TypedInstanceId \| StringSegment` | What a pool member *is* here, which decides the selecting syntax (`instance_from:` vs a `{name}` embed) and the enumerating key (`instances:` vs `members:`) (§14.4). Orthogonal to `pool_shape`: DDS and SOME/IP share a shape and differ in carrier, DDS and Zenoh share a carrier and differ in shape. `None` iff `pool_shape` is `None` — a transport that admits no substitution has nothing to carry. |
| `supports_machine_lifetime_subscribe` | `bool` | deploy.yaml `machines.<name>.subscriptions:` is realised end-to-end here (§13), which is narrower than the general PubSub capability. |
| `buffers_outbound` | `bool` | The router holds sends to a target in a per-target `OutboundBuffer` until the peer signals it is ready (§10.10). Also makes deploy validation reject a §14.4 pool binding when the machine declares `outbound_buffer:`, because a buffer gates on one address and a pool has many. |
| `supports_multi_instance_server` | `bool` | Inbound messages carry a peer-identifying instance dimension, so the machine can host a multi-instance server pool (§14.4). |
| `supports_inter_partition_ipc` | `bool` | Transport may carry traffic between the OS processes a `partitions:` split creates (§14). |
| `supports_cross_target_reply` | `bool` | An RpcReply for a request sent to target A can arrive from a different target B, because correlation goes through a lookup table keyed on a sender-minted identifier. `false` where the reply path is bound to the request at the protocol layer (Zenoh `session.get`) or where there is no `RequestReply` capability. Gates a `reply_from:` set wider than the binding's own target (§14.6). |
| `serves_open_instances` | `bool` | A binding of an open machine, or to one, may be on this transport (`instances: open`, docs/adr/0113, D7): its link names its sender (§10.9 invariant 10) and it keeps a mailbox per sender. `https` alone. Gates `mesh/deploy-invalid-instances`, whose message names the transports from this registry. |
| `server_deadline_notice` | `Unsupported \| DropSilently \| ActiveError` | What the requesting peer observes when `server.response_deadline_ms` elapses (§9.5.1). Deliberately **not** a boolean: whether the deadline can be armed and what the peer learns when it fires are different questions, and the second is author-visible — it decides which `RpcStatus` the requester's failure carries, and therefore what the client document can branch on. `ActiveError` where an answer has somewhere to go — a reserved protocol slot (SOME/IP `MT_ERROR` / `E_TIMEOUT`), the request's own return stream (custom_tcp), or the paired reply topic (DDS); `DropSilently` where releasing the parked handle is the only signal available (Zenoh `Query`); `Unsupported` where no server arm parks anything a deadline could bound, which makes the knob a parse-time reject rather than a silent no-op. The parse-time rejection enumerates the realising transports from this registry rather than from prose, so a new arm reaches the diagnostic with its descriptor. |

`https` (§22) is the one transport both cores serve: the generated C++ `TransportRouter` carries its client side as an arm, and the host core carries both sides, so neither emitter refuses it. Which host cores have an adapter for it is still per language (§19, "What a host core refuses"): the Rust core's alone so far.

Adding a transport touches more than the registry entry and the template: typed topology state, codegen inputs, the runtime, tests and this document's §8.2 matrix follow. §6.4 is the single step-by-step list; the template's `#error` fallback still catches a missing template arm at C++ compile time.

**Future extensions**: `conformance_level: Complete | Degraded` (validated against deploy.yaml declarations), `max_payload_bytes: Option<usize>` (envelope size validation at build time).

#### 10.4.3 Conformance Verification

A transport is verified against the §10.4 contract by:

1. **Build-time (sce-build)**: Pattern capability check — `TransportDescriptor::capabilities` must include the pattern's required category. Violation is a hard build error.
2. **Build-time (sce-build)**: Required binding fields — `TransportDescriptor::required_binding_fields` must all be present in deploy.yaml. Violation is `TopologyError::MissingBindingField`.
2b. **Build-time (sce-build)**: Closed binding-key set — every key on a binding must be either a typed schema field or a member of `required_binding_fields` + `optional_binding_fields`. Violation is `DeployError::UnknownBindingField`, raised at parse time so it covers bindings the SCXML does not yet send to.
3. **Runtime (mesh conformance suite, Session E2)**: The IRP distributed harness (§16.8) runs identical tests over single-process and distributed modes. A transport that drops, reorders, or duplicates events (without dedup suppression) will produce verdict mismatches, surfacing the conformance violation.
4. **Runtime (seeded fault injection, Session E2)**: Disconnect the transport mid-test. The engine must receive `error.communication` within one macrostep. The test verifies event delivery, `reason` payload, and macrostep boundary compliance.

**Status**: gates 1 and 2 are active. Gates 3 and 4 are Session E2 scope (§16.9) and not yet implemented. Today's runtime evidence for transport conformance is the 44 mesh ctest fixtures catalogued in [`docs/SCE_MESH_CONFORMANCE_MATRIX.md`](docs/SCE_MESH_CONFORMANCE_MATRIX.md) — per-sender FIFO is asserted wire-level by `mesh_custom_tcp_runtime_verification`, duplicate tolerance by the §10.5 fixtures, and fault-signal emission by the §16.7 liveness fixtures. These ctests verify the transport primitives that gate 3 will consume; they are not the gate 3 suite itself.

#### 10.4.4 Connection-oriented pattern realization

§8.2 states which patterns a transport supports; this section states how a **connection-oriented** transport realizes them. It applies to any transport whose peers are joined by a bidirectional stream and which has no broker or routing fabric in between — `custom_tcp` is the in-tree instance.

The enabling property is that one connection is duplex. Every pattern that needs a return leg reuses the stream that carried the outbound leg:

| Pattern | Return leg |
|---|---|
| `RequestReply` | The reply is written on the stream the request arrived on. |
| `FieldAccess` | Identical to `RequestReply`; `field.notify.X` is the reply. |
| `PubSub` | Notifications are written on the stream the `event.subscribe.X` arrived on. |
| `FireForget` | No return leg. |

Two consequences are normative, because they change what the transport guarantees rather than merely how it is built:

1. **The stream is the responder identity.** A pending request records the connection it left on, and a reply is admitted only from that connection. `source` is written by the sender and therefore cannot be the gate: a peer that learns a correlation id must not be able to retire another peer's pending request. The check runs *before* the correlation entry is consumed, so a rejected reply leaves the request answerable and raises §16.7 row 14.

   This is why `supports_cross_target_reply` is `false` for such a transport. Another target is by definition another connection, so its reply has no entry to reach. The property that removes the mis-correlation risk is the same property that forecloses a wider responder set — a `reply_from:` set wider than the binding's own target is rejected at parse time (§14.6).

2. **A subscription lives exactly as long as its connection.** The subscriber registry holds the connection, so a peer that hangs up is unsubscribed by that fact alone. There is no expiry timer, no liveness probe, and no retained-session negotiation; a dead subscriber is dropped on the next fan-out. Registration is keyed on the subscription axis — the event-name suffix shared by `event.subscribe.X`, `event.unsubscribe.X` and `event.notification.X` — so a peer subscribed to one axis is not woken by another. A key-scoped fabric cannot make that distinction and must publish to every subscriber on the key.

A server on such a transport requires no address for its clients, and correspondingly no per-server binding field: it is addressed by the device's own `transports.<name>.listen:` endpoint, and it answers whoever connected. This is what lets it serve a peer that dialed from an ephemeral port.

### 10.5 Duplicate Suppression

Per-envelope duplicate suppression is a **mesh runtime responsibility**, not a transport-layer one. Runtime maintains a **per-sender recent-id window**:

```cpp
template <std::size_t Capacity>
struct DedupWindowT {
    // Ring buffer of UUID v7 envelope ids from this sender. Window size is
    // configurable; default 256 entries ~= 4KB per sender.
    std::array<std::array<uint8_t, 16>, Capacity> recent_ids;
    size_t head;
};
template <std::size_t Capacity>
using DedupRouterT = std::unordered_map<std::string /*sender*/, DedupWindowT<Capacity>>;
```

The size is declared per machine and reaches the runtime as the template argument, so a build carries no runtime fallback:

```yaml
machines:
  brake:
    source: brake.scxml
    dedup:
      window_size: 512     # omit the section for the 256 default
```

It is a **template** argument rather than a constructor parameter because `recent_ids` is a `std::array` member: a runtime size would move the per-sender window to the heap, and that window is constructed on the receive path the first time a sender is seen. The cost of raising it is linear in both directions — 16 bytes per entry per sender, and one comparison per entry on every inbound envelope, since admission scans the ring. `window_size: 0` is rejected at parse time (`mesh/deploy-invalid-dedup-window`): it is not a narrow filter but no filter, and a deployment that declared it would still read as having duplicate suppression configured. There is deliberately no upper bound — the cost is stated and linear, and any ceiling would be a guess at someone's sender rate.

**The windows are as many as the links** (amended by `docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md`, D1). An envelope's `source` is only what its writer wrote, so a window keyed by every source an envelope claims is a table any writer can grow without end. A host core keeps one window per link its host admitted (the link that names the sender, §10.9 invariant 10), keyed by the link and never by the envelope's own word, and an envelope whose `source` is not its link's is refused before a window is made for it: the Rust, Kotlin and Swift cores' receive halves take the link with every envelope (`Inbound::admit(link, ..)`). The generated C++ router, whose transports name no link on every path (a Zenoh queryable, a SOME/IP server handler), keeps windows for at most as many sources as its deployment declares machines plus the peers it binds, the number the build gives `DedupRouterT`'s constructor; a source past the bound makes no window and its envelope is dropped (`DedupResult::SenderRefused`), and on the `https` binding, whose link names the sender, a source the link does not name is refused before the window as in the host cores.

On envelope receipt, once an envelope that arrived on a link naming its sender has been held to it (§10.9 invariant 10), so that a window is written only by the sender it is kept for:
1. Look up the window of the link the envelope arrived on (`dedup_[envelope.source]` in the C++ router, where the two are one name once the link has held the envelope to it, and the bounded roster above where no link is named).
2. If `envelope.id` is already in the window → drop (duplicate), unless it is a request whose reply left (below).
3. Otherwise, insert into window, forward to engine.

**A duplicate request is answered, not dropped** (amended by `docs/adr/0107-a-server-keeps-a-durable-session-per-key-and-a-client-reaches-it-by-mesh-over-http.md`, D4). For an envelope of pattern `RpcRequest` that carries an `invoke_id`, the responder keeps, in the sender's window entry for the request's `id`, the reply the first copy produced: the envelope the machine sends as a reply (§8.1, §10.7) carrying that `invoke_id`, as the bytes that left, which is the only reply that request has (a second one is refused, §10.7). A duplicate of a request whose reply left is answered with those bytes, sent back on the binding the duplicate arrived on, and the engine is not told the request again; the requester's own window drops the reply if the first copy reached it. A duplicate of a request still being handled (no reply made yet, or a reply held for its checkpoint, §10.11) is dropped, and the reply goes once, when it leaves. So a requester whose transport lost a reply after the responder acted gets the answer it would have had, instead of running into its deadline. The kept reply is bounded by the window: **an entry leaving the window drops its reply**, so the cache holds at most `window_size` replies per sender, and a request repeated after its id left the window is taken as a new one. On a durable stream (§10.11) a repeat is told by its sequence number before the window sees it and answered with the acknowledgement, so the reply cache serves the bindings that have no durable receipt. A machine with `persistence: checkpoint` keeps the replies in its checkpoint, so a requester that retries across a responder's restart still gets the first answer. Built in the Rust host core (`backends/rust/mesh/src/inbound.rs`); the Kotlin and Swift cores and the generated C++ `DedupRouter` drop a duplicate request as before.

**An instance of an open machine is judged by its completion records** (amended by ADR 0113, decision D5). One instance's requests go to several sessions (`key_from: data.<field>`), so no window sees its numbers one after another, and a window bounded by count lets a repeat older than it run again. Under `receipt: durable` the receiver judges an envelope of an instance of an open machine by *completion records* instead (RIFL, SOSP 2015): the instance numbers its envelopes within its incarnation (`sequence_no`) and carries with each exchange its low-water mark, the lowest number whose answer it has not (`Sce-Mesh-Mark`, §22.3); the session that runs a request keeps a record of it (incarnation, number, the reply) in the write that keeps its effect and answers a repeat from it; an envelope numbered below the mark is one whose answer the instance has, and is not run; and a record is dropped below the mark the store holds, never below one a process saw, and with all of them when the member stands under a later incarnation. Incarnation and mark are judged again as the envelope runs, since either may have moved while it waited, and the last judgement is the store's (§10.11). What a session keeps of an instance is then at most what the instance has in flight. Under `receipt: transport` an instance is judged by the window above, as any sender is, whose guarantee it then has. Built in the Rust host core (`Inbound::admit_member`, `Router::receive_member`).

UUID v7's monotonic ms-prefix makes the window a time-bounded sliding filter: a 256-entry window at 1000 events/sec per sender covers 256 ms — longer than any practical retransmit window.

Transports that **inherently suppress duplicates** (TCP single stream, SOME/IP over TCP) may skip the dedup layer; a transport descriptor flag `supplies_dedup: true` disables the runtime check. In-tree transports:

| Transport | `supplies_dedup` |
|---|---|
| local, shm | `true` (in-process queueing cannot duplicate) |
| custom_tcp | `true` (single TCP stream per sender) |
| someip (TCP) | `true` |
| zenoh_keyexpr (reliable) | `false` (application id dedup still runs — router reordering possible) |
| udp, generic unreliable | `false` |

### 10.6 Sequence Ordering Buffer

§10.1 classifies per-source FIFO as the transport's responsibility: TCP-based substrates deliver in order by construction, UDP-based substrates may reorder. SCXML state transitions are order-sensitive — `brake.press` arriving after `brake.release` leaves the system in the braking state until another press. The mesh runtime closes this gap for UDP-backed bindings via a sequence-ordered admit layer that sits alongside §10.5's dedup filter.

The design mirrors §10.5: per-binding declaration in deploy.yaml + runtime buffer emitted only when the transport cannot provide the guarantee natively. TCP-based bindings pay zero runtime cost.

#### 10.6.1 deploy.yaml schema

```yaml
topology:
  ecu1:
    machines:
      brake:
        ordering:                   # NEW — per-machine receiver buffer timings
          gap_timeout_ms: 100       # required if section present (no field-level default)
          tick_period_ms: 50        # required if section present
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: motor/cmd
            ordering: required      # per-binding; default "none"
```

The two `ordering` keys answer different questions:

- **Per-binding `ordering:`** (under `bindings.<target>`) — *whether* the route enforces FIFO. Values: `none` (default — engine sees arrival order) | `required` (per-source FIFO guaranteed by either the transport or the runtime buffer).
- **Per-machine `ordering:`** (sibling of `bindings:`) — *how* the receiver buffer behaves once activated. Both fields are required when the section is present so a partial override cannot leave the relationship between the two values implicit; omit the section entirely to accept the defaults (100 ms / 50 ms — module constants `DEFAULT_GAP_TIMEOUT_MS` / `DEFAULT_TICK_PERIOD_MS` in `sce-build/crates/emit/src/mesh/deploy.rs`, the single source of truth). Validation (`mesh/deploy-invalid-ordering-timings`): both fields must be positive AND `tick_period_ms` must be strictly less than `gap_timeout_ms` (Nyquist), so a missed sequence is detected within `gap_timeout + tick_period`.

#### 10.6.2 Dispatch decision

| Transport | `ordering` | Behavior |
|---|---|---|
| local, shm, custom_tcp | `required` or `none` | Transport supplies order natively — zero runtime cost. |
| SOME/IP `protocol: tcp` | `required` or `none` | Transport supplies order — zero runtime cost. |
| zenoh_keyexpr | `required` | Runtime `OrderingBuffer` activated; envelopes sorted by sender-stamped `sequence_no` before dispatch. |
| zenoh_keyexpr | `none` | Current §10.1 contract — arrival order. |
| SOME/IP (UDP default) | `required` | Runtime `OrderingBuffer` activated. |
| SOME/IP (UDP default) | `none` | Current §10.1 contract. |
| DDS (any QoS) | `required` | Runtime `OrderingBuffer` activated. |
| CAN | `required` | **Rejected at topology stage** — broadcast bus cannot represent a per-(sender, receiver) sequence domain. Use `ordering: none` or switch transport. |
| CAN | `none` | Current §10.1 contract. |

The registry predicate pair is `supplies_ordering` (transport provides native FIFO) and `ordering_representable` (receiver, given a sender-stamped `sequence_no`, can reconstruct per-sender order). CAN is the sole `ordering_representable = false` transport: every frame reaches every bus participant, so a per-(source, target) sequence domain does not exist on the wire.

#### 10.6.3 Sequence stamping

Each sender maintains a per-target monotonic counter, and the counter numbers exactly the envelopes the receiver orders (§10.6.4). When the target binding has `ordering: required` on a non-ordered transport, every envelope the sender writes for that target takes the next number, except an `RpcReply` or a `FieldNotify`, which takes none: the receiver passes those past its buffer, so a number one of them took would be a number the receiver waits for and never orders, a gap it holds every later envelope behind for `gap_timeout` and then reports as `ORDERING_GAP` (§16.7 row 12). An `<invoke type="sce:mesh-rpc">` request is numbered on the same counter as a `<send>` to the same binding, so the receiver orders the two as one stream. A subscription (`EventSubscribe`, `EventUnsubscribe`, §13) carries no correlation and must not cross the subscribe or unsubscribe before it, so where it travels as an envelope it is ordered and numbered like a send.

The rule is every core's, each applying it where it writes an envelope for a target:

- The generated C++ router has one stamping step (`stampSequence`), taken in the mesh-send-callback immediately before `route_send`, on a mesh-rpc request before the request reaches a transport, and in `init()` and `shutdown()` on the deploy.yaml machine-lifetime subscribe and unsubscribe. It and `admitOrdered` ask one predicate (`sequenced`). A subscription its transport realises natively (SOME/IP service discovery, a Zenoh subscriber, a DDS reader) puts no envelope on the wire and takes no number. Its server's replies (`RpcReply`, `FieldNotify`) leave through the transport's reply path (`handleServerResponse`), which stamps nothing.
- The Rust, Kotlin and Swift host cores ask one predicate per core (`sequenced` in the core's receive half) in the one write step that `Router::send` and `Router::invoke` share, and again in the receive half's admit, so the two halves of a core cannot disagree about which envelopes are numbered.
- On a binding with durable receipt (§10.11) every envelope is numbered, a reply included, because the number is also what the receiver acknowledges and what a resend is matched by; the exemption above applies only to a binding without it. Only the Rust host core carries durable receipt, and the build refuses a durable binding for the C++ router.

The counter itself:

- Scope: per-(sender machine, target binding). Different targets on the same machine have independent counters.
- Start: 1, the number the receiver's buffer expects first of a stream it has no state for (§10.6.4).
- Type: `uint64_t`. At 1 kHz per target the counter wraps after ~5.8 × 10⁸ years; no wrap guard.
- Concurrency: the C++ counter is a `std::atomic`. The mesh-send-callback and a mesh-rpc request stamp on the engine's step thread, but `init()` and `shutdown()` stamp the machine-lifetime subscriptions off it; each draws a number no other draws, and the receiver's buffer restores the numbered order whichever left first. A host core is sans-IO and is called by one thread at a time; its host serialises the calls.
- Wire: envelope field `sequence_no` (CBOR integer key 14, optional). Absent when the sender is not on an ordered route, and on an `RpcReply` or `FieldNotify` of a binding without durable receipt. A receiver with an active `OrderingBuffer` that observes an envelope it orders without `sequence_no` drops the envelope and raises `error.communication` with `reason = "missingSequence"` (§16.7 row 11). Topology guarantees all senders on an ordered route stamp the field; a missing value signals an out-of-sync sender. Pre-release wire format, no backward-compat shim.

#### 10.6.4 Receiver buffer

`OrderingBuffer` holds per-source state: `next_expected_seq` (starts at 1) and a sorted map of buffered envelopes. On `admit(source, env)`:

1. If `env.sequence_no == next_expected_seq` — dispatch immediately, increment `next_expected_seq`, then drain any contiguous higher sequences already buffered.
2. If `env.sequence_no > next_expected_seq` — buffer with an arrival timestamp.
3. If `env.sequence_no < next_expected_seq` (post-fast-forward straggler) — drop silently.

`next_expected_seq` starts at 1, the number a sender stamps first (§10.6.3), for every source the buffer has no state for, whatever number arrives first: an envelope that overtook the first of a fresh stream waits for it like any other ahead of sequence, and the two are dispatched in order. A buffer that joins a stream after its start (a receiver whose buffer state was lost, by a restart that restored no checkpoint, or that listens to a stream already under way) does the same: what arrives waits behind the gap below it, and once that gap has waited `gap_timeout` the receiver raises `ORDERING_GAP` for it and dispatches from there. So every number from the first is either dispatched or reported lost, and the only envelope dropped silently is one already dispatched or reported. A checkpointed receiver restores `next_expected_seq` with its buffer (§10.11), and a durable stream is expected from the number after the last its receiver admitted (§10.11).

`tick()` fires gap timeouts: for each source whose `next_expected_seq` has been blocked longer than `gap_timeout`, fast-forward past the gap, raise `error.communication` with `reason = "ORDERING_GAP"` and the lost range carried in `_event.data.lost_seq_lo` / `lost_seq_hi` (§16.7 row 12), and drain buffered envelopes now contiguous with the new `next_expected_seq`. The generated `TransportRouter` owns a periodic tick thread that drives `tick()` at the deploy-supplied `tick_period_ms` cadence; cross-source gaps and gap-at-stream-end (no further inbound traffic) are recovered within one tick plus `gap_timeout`. `gap_timeout` and the tick cadence both come from the per-machine `ordering:` block in deploy.yaml (§10.6.1) — the receiver runtime carries no fallback constant, the values are emitted into the generated router verbatim. Defaults (100 ms / 50 ms) apply when the `ordering:` section is omitted; the parser enforces Nyquist (`tick_period_ms < gap_timeout_ms`).

An envelope the buffer orders (any pattern but the two below) that reaches an ordered route without `sequence_no` is dropped and `error.communication` with `reason = "MISSING_SEQUENCE"` (§16.7 row 11) is raised, carrying `source` and `envelope_id` in `_event.data` for diagnosis. Topology guarantees all senders on the route stamp `sequence_no`; the event surfaces a sender drift condition.

Interaction with §10.5 dedup: the generated admit path is `admitOrdered`, which chains dedup → ordering → dispatch internally. A single generated method body; the `ordering: required` + `needs_dedup` composition introduces no code duplication.

Interaction with correlation-keyed patterns: `RpcReply` and `FieldNotify` envelopes carry `correlation_id` (or the `invoke_id` of their request, §10.7) and match pending requests by that field, so their order across the wire is irrelevant to correctness. Every core's receiver passes them past the buffer to avoid paying reply latency for an order invariant no handler depends on: the generated C++ `admitOrdered`, and the receive half's admit in the Rust, Kotlin and Swift host cores. It does so whether or not one carries a `sequence_no`: a numbered one neither anchors the sender's stream nor waits behind a gap in it, and its number is not one the stream waits for. The bypass skips the buffer and nothing else: such an envelope still meets the §10.5 duplicate window, so a copy the transport delivered twice reaches the engine once. Their senders give them no number (§10.6.3), which is what keeps the stream they bypass free of gaps. On a binding with durable receipt (§10.11) there is no bypass: every envelope is numbered and ordered, and a reply waits for the envelopes numbered before it like any other.

Per-source state (`state_` map inside `OrderingBuffer`) is bounded by the `deploy.yaml` machine roster — same argument as §10.5's DedupRouter; no eviction policy.

### 10.7 `_event` Field Wiring for Distributed Events

W3C §5.10.1 defines the standard `_event` fields. SCE Mesh populates them deterministically from envelope fields:

| `_event` field | Single-process single instance | Distributed (from inbound envelope) |
|---|---|---|
| `name` | dispatched event name | envelope `type` |
| `type` | `"internal"` or `"external"` | `"external"` (all mesh-delivered events are external per §5.10.1) |
| `sendid` | `<send>`'s id attribute or generated | envelope `subject` (or unset if not `<send>`-originated) |
| `origin` | unset (internal) | `mesh://<envelope.source>` (URI form; portable target spec) |
| `origintype` | unset (internal) | `"http://www.w3.org/TR/scxml/#SCXMLEventProcessor"` for inter-SCXML mesh traffic; transport-specific URIs for bridged traffic (e.g., `"sce:mesh/someip"` for raw bus events) |
| `invokeid` | unset | envelope `invoke_id` as RFC 4122 §3 canonical text (`xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`, lowercase), or unset if the envelope carries none |
| `data` | payload | deserialized per envelope `datacontenttype` |

These fields are surface-compatible with local execution — an author's `<transition cond="_event.origin == 'mesh://chassis'">` works identically whether the event arrives locally or via any transport.

**An instance's origin** (amended by ADR 0113, decision D2). An event from an instance of an open machine (§10.9 invariant 11) has `origin` `mesh://<machine>/<instance>`, each segment percent-encoded: the two-segment shape, beside `mesh://<machine>` and the session endpoint's three segments (§9.6.2). A document answers it with `<send targetexpr="_event.origin">`, as W3C §5.10.1 has it, and may keep the text and send to it later, within the instance's lease; a `sce-static` document declares the route `mesh://<machine>/{instance}` in `sce:targets` (ADR 0005, decision 3), an RFC 6570 template whose one variable expands to an instance id. A literal `target="#<machine>"` of an open machine names no one, and is refused when its machine is generated (`mesh/topology-open-machine-named-literally`).

**An address says for whom it was given** (amended by ADR 0116, the amendment of 2026-12-28; the model `docs/formal/PersonAddresses.tla`). Where the instances of the open machine act for persons (`members.person`, §14), the `origin` of an instance's event has a parameter after the pair: `mesh://<machine>/<instance>;for=<tag>` while a person stands there, the tag 22 characters of base64url that are the same for one person at one instance and tell a reader nothing of who they are, and `;for=nobody` while nobody does. A send to an address with a tag reaches that person at that instance, signed in again or not, and nobody else; one to `;for=nobody` reaches whoever stands there for nobody; and one to the address without either reaches nobody, since it does not say. What is refused is told to the session that sent it: row 2 of §16.7, row 3 once it was tried under a retry policy, row 15 where an outbox judged it (§10.11); an `<invoke>` ends as one whose peer cannot be reached. A document therefore keeps `_event.origin` whole, as one text of at most 99 bytes and the machine's name, and a `sce-static` one that gives it a shorter place is refused when its machine is generated (`mesh/topology-origin-past-bound`), as is a literal that names an instance and not that it is for nobody. The route `mesh://<machine>/{instance}` admits every form. Without `members.person` an address is `mesh://<machine>/<instance>` and reaches whoever stands there when the send is made. Only the Rust host core makes and judges these addresses; every other core answers one as it answers an instance's origin, as no peer of its own.

`invokeid` is the only one of these fields that also makes the **return** trip. The engine re-emits it on a `<send>` executed while that event is being processed, mirroring §scxml-6.4.1's child-to-parent propagation, and mesh extends the same mechanism to replies: it is how a server's `service.response.X` is matched back to the request that caused it. On a server role the field therefore carries the correlation established per §8.3 — the requester's invoke id when the request came from `<invoke type="sce:mesh-rpc">`, and a server-minted id when it arrived as a plain `<send>`. Every other field in the table is inbound-only.

**A reply names the request it answers** (`docs/adr/0240`, the Correlation Identifier pattern). The id a send carries out is the one of the event being processed, which is the request only while the request is being processed. A document that answers in a later macrostep (it asked another machine first) keeps the request's `_event.invokeid` in its datamodel, which a checkpoint keeps with the rest of it, and names it on the reply: `<send target="#client" event="service.response.X" sce:answers="asked"/>`. The expression is a text of a `datamodel="sce-static"` document, computed when the send runs, and the attribute is taken only on a send whose event the target's peer table lists as a reply (§8.1); `docs/SCE_ACCEPTED_SUBSET.md` §2.15 has the refusals. Printed by the Rust lane; every other lane refuses the attribute by name (`generate/unsupported-feature`).

**A reply answers only a request of the peer it goes to.** A send of an event the deployment names as a reply to its target (§8.1) that carries an `invoke_id` is performed only when that id is the one of a request the target's link sent this machine and that no reply has answered yet. Any other id (a request another peer sent, one already answered, one the responder no longer holds, or text that is no wire id) raises `error.communication` with `reason = "SEND_FAILED"` (§16.7 row 2), naming the id in `transport_error`, and nothing is written: a reply meant for one peer never answers, nor fills the §10.5 reply cache of, another's request. A reply sent with no request current carries no `invoke_id` and is delivered as the event it names, as before. The responder holds a request open to its answer on every binding: on one with a §10.5 window, in the window's entry for it; on one whose transport suppresses duplicates itself, by itself, no more per sender than a window holds ids (the earliest goes first), and in the checkpoint (§10.11) as the reply cache is. A causal route (§10.12) is such a binding, and the group is its link: a request the route delivers to a copy is open to one reply of that copy, which goes out as a change of the route, and one the layer refuses (`noRoomForHistory`) leaves the request open. Built in the Rust host core (`backends/rust/mesh/src/inbound.rs`, `Router::send`); the Kotlin, Swift and C++ cores stamp the id the engine handed them as before.

#### 10.7.1 Structured `_event.data` for `error.*` events

W3C SCXML 1.0 does not prescribe a `_event.data` schema for `error.execution` / `error.communication`; the spec only fixes the event names (§5.10.1). SCE Mesh pins a **JSON-shaped convention** so authors have a stable contract:

```
_event.data = {
  "errorName":    "execution" | "communication" | "invoke",
  "reason":       "<machine-readable reason code>",       // required
  "detail":       "<human-readable detail, optional>",
  "source":       "<envelope.source or null>",            // communication, invoke
  "sendid":       "<originating sendid or null>",         // when applicable
  "envelope_id":  "<UUID v7 as RFC 4122 text, or null>",  // communication only
  "invoke_id":    "<UUID v7 as RFC 4122 text, or null>"   // invoke-related only
}
```

`errorName: "invoke"` is the `_event.data` of `error.invoke.<id>` raised for a `<invoke type="sce:mesh-rpc">` whose reply carried a non-`Ok` `rpc_status`, or whose deadline elapsed before any reply (§9.5). Its fields:

- `reason` — the `rpc_status` as the name `stdlib/mesh/rpc_status.scxml` declares for it (`deadlineExceeded`, `unavailable`, …), read through the generated enum's declared-name accessor rather than a list kept beside it, so the vocabulary of record is the only spelling. The enum is a closed set, so an envelope carrying an undeclared status never decodes and never reaches this path.
- `detail` — the reply's `rpc_error_message`, or absent when it carries none.
- `source` — the replying envelope's `source`; absent for the deadline the requester synthesizes itself, since no peer answered.
- `invoke_id` — the request's wire `invoke_id` as RFC 4122 text (the form of `_event.invokeid`, §10.7), the value the reply correlated on.

The synthesized deadline takes the same shape as a peer's `DeadlineExceeded` reply, so one transition guard serves both.

Reason code catalog for `error.communication` is in §16.7. `error.execution` reason codes are SCE-internal; the canonical list is below. Every code of both lists is a name `stdlib/engine/error_reason.scxml` declares, spelled as it declares it and written by every runtime through the generated enum's declared-name accessor, the vocabulary every engine raises `error.*` with (docs/adr/0106, #111):

| `reason` | Origin |
|---|---|
| `invokeTypeUnsupported` | `<invoke type=…>` type URI not recognized (e.g., foreign processor or `sce:mesh-rpc` on a reference impl without the extension) |
| `invokeSrcNotFound` | `<invoke type="sce:mesh-rpc">` setup could not resolve its target to a live dispatch path: `src="#X"` references a machine not registered in deploy.yaml, or `srcexpr` evaluated to a name / shape the static topology does not cover (§9.5), or an `instance_from:` placeholder for a SOME/IP pool binding resolved to an instance outside the declared `instances: [...]` set (§14.4). No envelope reached the wire. |
| `invokeChildInitFailed` | remote child raised an error before reaching its first stable configuration |
| `reservedParamConflict` | build-time: `<param>` shadows a `_mesh_*` reserved name (build fails before runtime; reason surfaces only if an out-of-band document bypasses the build tool) |
| `sessionTransportUnavailable` | remote `<invoke type="scxml" src="#peer">` names a declared mesh machine, but the deployment attaches no transport binding between the two peers, so the parent raises locally without wire traffic (§9.6 L1396) |

Foreign W3C SCXML 1.0 processors that do not implement SCE Mesh will raise `error.execution` with their own `_event.data` shape (if any). Documents that must be portable between foreign and SCE processors should guard on `_event.name == 'error.execution'` only, not on `_event.data.reason`. SCE's own error handlers may read `_event.data.reason` reliably for diagnostics and recovery logic.

### 10.8 Delayed Send + Cancel (Cross-Process)

Per W3C §6.2.4, `<send delay="5s" id="later">` queues an event for future delivery, cancellable by `<cancel sendid="later">`. Distribution extends this as follows:

**Sender-hold model**: the delay timer lives at the **sender** side. The envelope is not emitted until the delay expires:

```
t=0    <send delay="5s" id="later" target="#peer" event="e1">
         parent scheduler queues { emit_at=t+5s, id="later", envelope=... }
         no wire traffic yet
t=1s   <cancel sendid="later"/>
         parent scheduler removes the queued entry
         no wire traffic at all — perfectly cancelled
```

**Emit boundary**: if the delay expires before cancel, the envelope is sent. Once on the wire, `<cancel>` downgrades to **best-effort**:

```
t=0    <send delay="50ms" id="fast" target="#peer" event="e2">
         scheduler queues with emit_at=t+50ms
t=50ms scheduler emits envelope to transport
         wire traffic begins
t=51ms <cancel sendid="fast"/>
         local record removed; a BestEffortCancel control envelope is
         emitted with the same envelope id and rpc_status=Cancelled.
         Peer may or may not have already processed the original event.
```

**Guarantees**:
- Cancel **before** emit_at: deterministic, no peer observes the event.
- Cancel **after** emit_at: peer *may* have processed the event. The cancel control envelope tells the peer to *stop processing if not yet delivered to the SCXML engine* — specifically, if the event is still in the receiver's transport-side inbox (queued but not raised), the runtime removes it; if already delivered to the engine, cancel is a no-op.
- Cross-process cancels **cannot unwind** effects of an already-processed event. Author must design for this (e.g., compensating transitions).

**Tracking**: the sender's scheduler maintains `{sendid → (emit_at, envelope)}` for unfired delays. Cancel is a local hash-table removal. Emitted sends are tracked in a short-lived `{sendid → envelope.id}` so cancel after emit can generate the best-effort control envelope.

### 10.9 Origin Identity — `source` vs `routing_id`

Mesh distinguishes **document identity** from **session identity** on every envelope:

- **`source`** (CBOR key 1, required, string) — the sending machine's stable document name, i.e. the deploy.yaml `machines.<name>` key and the SCXML `name=` attribute. This is the identity that survives across restarts of the same machine and is the axis SCXML authors reason about (`_event.data.source`, `error.communication.target`, liveliness `sce/live/<machine_name>` keyexpr).
- **`routing_id`** (CBOR key 15, optional, 16-byte UUID v7) — a per-router identifier generated once at `TransportRouter` construction and stamped on every outbound envelope. This is the identity that discriminates two running routers hosting the same document name — two processes each hosting one instance of the same machine generate distinct `routing_id`s at ctor time, so a peer that receives both can tell their echoes apart. A SOME/IP server pool on one process shares a single `routing_id` across its N sessions: self-echo filtering is a router-level property (one transport session per router on each backend), and every in-tree echo site (Zenoh server put-sub) is excluded from the pool shape (§14.4) so the single router-scoped identity is sufficient.

**Invariants**:

1. **Outbound stamp** — every envelope leaving a `TransportRouter` MUST carry `routing_id = self.routing_id_`. Generated code stamps this at every construction site (mesh-send-callback, machine-lifetime subscribe/unsubscribe, `error.communication` raises, mesh-rpc requests) so no outbound path bypasses the stamp.
2. **Self-filter axis** — echo-suppression sites (e.g. the Zenoh server put-subscriber that observes its own publish on a shared key, liveliness observers that see their own token) compare `env.routing_id` against the local **router's** `routing_id_` — not `env.source` against `machine_name`. Routing_id is router-scoped (see invariant 7): under §14.4 server pool, sibling sessions within the same router share this single value, so echo-suppression operates at router granularity rather than per-session. Same-document, different-router envelopes (the scenario a future multi-router topology would introduce) pass through the filter; same-router wire echoes are dropped. An absent `routing_id` (decoded from a peer backend that has not yet been migrated) compares unequal to the local value and therefore passes the filter — cross-backend rollout does not disturb echo semantics during the transition.
3. **SCXML invisibility** — authors do not see `routing_id`. It is not exposed in `sce:` attributes, `_event.data`, or any datamodel surface. `error.communication.target` carries `machine_name` (document identity); author rules `cond="_event.data.source == 'motor'"` reason over the stable axis.
4. **Liveliness axis stays on document identity** — Zenoh's `sce/live/<machine_name>` keyexpr, `CommunicationError.target` for `PEER_PARTITIONED`, and `peer_last_seen_` keying are document-level concepts: "is this machine reachable" is answered by the deploy.yaml roster, not by individual sessions. Under multi-instance (§14.4), a token remains alive while any session of the machine is up; partition is raised only when the last session drops.
5. **Sender-identity keying stays on `env.source`** — containers that key on sender identity (DedupRouter `windows_` §10.5, OrderingBuffer `state_` §10.6, `peer_last_seen_` §16.7 row 8) key on `env.source` (machine_name). This axis is correct under both single-session and §14.4 server pool topologies, by construction:
   - **R2 (DedupRouter)** — `env.id` is a fresh UUID v7 stamped per outbound emit at the mesh-send-callback site (unconditional). A pool router's N sessions emit through the same callback, so successive envelopes carry distinct ids regardless of which session raised them; cross-session id collision under one source is statistically impossible. Routing_id would not improve discrimination.
   - **R4 (OrderingBuffer)** — `seq_counter_{target}_` is a router-scoped member, incremented under one mutex per (router, target). A pool router's N sessions share a single monotonic axis per outbound target, so a peer's OrderingBuffer keyed on this source receives one well-ordered stream regardless of pool cardinality.
   - **T3 (`peer_last_seen_`)** — kept on document identity per invariant 4 (machine reachability is a document-level concept; aggregating across sessions is the intended semantic).

   The collision scenario this invariant was originally written to gate against — two routers contributing distinct sequence streams under one source — is **multi-router (cross-process) hosting of the same machine name**, not §14.4 single-router pool. That topology is not currently supported by deploy.yaml grammar (one machine declaration per ECU); if it is opened, a `(env.source, env.routing_id)` keying axis would become necessary and would be recorded as a new invariant under that gate.

   A child session (§21) does not open it. A child that takes part in Mesh is a machine of the deployment with a name of its own, and its endpoint is one per name for as long as its parent's lives: every session of the child (a state entered again, a restored parent) is attached to that one endpoint, so its sequence streams continue under its name and a peer keys them as it keys any machine's.
6. **Transport subscription lifetime is target-scoped, not (target, event)-scoped** — pub/sub transports (today Zenoh; SOME/IP eventgroups follow the same shape) express subscription state at the target granularity: one Zenoh `declare_subscriber` per keyexpr, one SOME/IP `subscribe` per `(service, instance, eventgroup)`. The logical SCXML refcount on `(target, event)` records how many regions hold each event axis; the transport-native declare/undeclare fires on the 0↔1 transition of the **per-target sum** of those axes. Concretely: `target_sub_live_count_[target]` counts the number of `(target, *)` axes with refcount > 0, and only its 0↔1 crossings reach the transport. A single `(target, event)` unsubscribe that drives its per-event refcount to zero MUST NOT tear down the shared transport subscriber while sibling `(target, *)` axes are still live.
7. **Dispatch is session-indexed, `sessions_` is the sole SSoT** — the generated `TransportRouter` stores hosted SCXML documents as `std::array<SenderEngine*, N_SESSIONS> sessions_`; every inbound path reaches engines through `dispatchToSession(env, session_idx)` (and the layered `admitInbound` / `admitOrdered` / `admitZenohInbound` variants that thread the index unchanged). There is no parallel `sender_` alias, no machine-level sender reference, and no dual vocabulary for pool vs non-pool routers. SOME/IP server-pool handlers resolve `msg->get_instance()` to a slot via `session_index_for_instance()`; every other inbound call site passes `0` because its path is not pool-dispatched (client-side SOME/IP, Zenoh server, custom_tcp, local/linkTo, ordering driveOrderingTick). `raiseCommunicationError` fans out to every `sessions_[i]` because transport-layer conditions (ordering gap, missing sequence, PEER_PARTITIONED) are observed on the router, not on a specific session.
8. **Reply-correlation tables are router-scoped; pool coexistence with router-scoped RPC clients is rejected at codegen** — three correlation containers observed on reply paths live one-per-`TransportRouter`, not one-per-session:
   - **`invoke_correlation_`** (§9.5 mesh-rpc) — `unordered_map<invoke_id, DeliverCallback>`. The callback closure is captured at `<invoke>` entry with the parent engine's `invokeId` string, so firing it raises `done.invoke.<id>` / `error.invoke.<id>` on one specific session; hosting multiple sessions would alias `invoke_id` entries and cross-deliver their completions.
   - **`active_invokes_`** (§9.5 mesh-rpc cancel) — `unordered_map<(target, field_suffix), uuid>`. Two sessions entering the same `<invoke>` site concurrently would overwrite each other's UUID, leaving one state-exit `<cancel>` with no entry to cancel.
   - **`pending_rpcs_`** (SOME/IP `<send>` RpcRequest) — `unordered_map<correlation_id, reply-event-name>`. The generated client-side receive handler dispatches the matched reply to `sessions_[0]` because no session identity is threaded through the correlation key. Under a pool router this hard-codes cross-session reply misrouting for any `<send event="service.request.*">` pattern.
   
   The structural remedy for all three tables would key their state on a `(session_idx, key)` axis, but no in-tree product surface calls for pool + client-RPC coexistence today — §14.4 Phase 6 motivation scopes pool to server-side replication of the same SCXML document. `sce-build` rejects the combination at codegen via `MeshCodegenPoolWithRpcClientUnsupported` (two `kind` arms: `MeshRpc` for `<invoke>` sites, `SomeipRpcRequest` for SOME/IP `<send>` Request-Reply patterns) so the runtime never observes aliasing. When a concrete consumer arrives, the reject lifts alongside the correlation-key migration in one commit — spec-design and implementation move together.
9. **A causal binding keys on the replica identity** — on a `delivery: causal` route (§10.12) the author of a change, and the column of every vector, is the **replica identity**: a 16-byte UUID v7 drawn when an incarnation of the copy begins and kept in the copy's journal beside the highest number it used. It is neither `source`, which names a kind of machine that may run more than once, nor `routing_id`, which a router draws at each construction and so changes at every restart while a replica's numbers continue (and which keeps its one role, the self-filter of invariant 2). It travels as the sender's own entry of `causal_vector` (key 20), so no key of its own is added; the repair partner a `causalVector` names, another replica, travels as its 16 bytes in key 22 (§10.12). This is the second axis invariant 5 foresaw, taken for causal bindings only; every other binding keys on `source` as invariant 5 says.
10. **Where a link names its sender, `source` is held to it** — invariant 5 keys every container of sender state on `source`, which the sender writes. A link that joins this machine to one peer, whose name the host authenticated, is the one thing on the receive path the sender did not write. So an envelope that arrives on such a link naming another machine as its `source` is dropped before anything keyed by sender sees it (the §10.5 window and its reply cache, the §10.6 buffer, a durable stream of §10.11, a request's correlation of §9.5 and §14.6) and before the machine is told: `_event.origin` `mesh://<source>` (§10.7) is never a name the link did not prove, and no link writes another machine's window. A name is as strong as the authentication the deployment put on its link (§18.1, §20.1, §22.5); `source` is never stronger than that. The drop is the host's to act on (close the link, revoke the credential), not the document's, and is no §16.7 row ("Scope of synthesis"): the Rust host core reports it as `RouterError::SourceNotLink { peer, source }`, the generated C++ router logs it. Which links name their sender:
   - **Every binding a host core serves (§19) but a causal one.** `wss` names the client by the path it dialed and the server by the URL the client dialed (§18.1); `zenoh_inbox` names the sender by the last chunk of the key it put under, which the router's access control guards (§20.1); `https` names the client by its path and its authenticator, and the server by its URL (§22.1, §22.5). A host core serves no transport whose link carries several senders; one that did would say so in the §10.4.2 registry, and its bindings would not hold `source` to the link.
   - **The generated C++ router's `https` client** (§22.8), which reads the mailbox of the one server it dialed.
   - **Not a causal route** (§10.12). A causal binding is a group: a member's change reaches a copy through any member or relay as its author wrote it, its tag intact, and its author is the replica of invariant 9, which the view admits. Its binding names no sender, on any transport.
   - **Not the C++ router's other transports** (`local`, `shm`, `someip`, `zenoh_keyexpr`, `custom_tcp`, `dds`). None authenticates a peer per link: a `custom_tcp` server answers whoever connected (§10.4.4), and a key expression, a SOME/IP service or a DDS topic is written by whoever may write it, so `source` there is the sender's word. A deployment that needs more authenticates below the transport (a Zenoh access-control rule, DDS Security) or above it (a signed payload, read by the host's admission).

   Built in every host core, each in its router's receive and refused to the host as its `RouterError`: Rust (`Router::receive`, `PeerConfig::link_names_sender`, `SourceNotLink`), Kotlin (`Router.receive`, `PeerConfig.linkNamesSender`, `SourceNotLink`) and Swift (`Router.receive`, `PeerConfig.linkNamesSender`, `.sourceNotLink`); and in the generated C++ router (`onHttpsInbound`).
11. **On a binding to an open machine the sender is the pair (machine, instance)** (amended by ADR 0113, decision D1) — a machine entry with `instances: open` runs as any number of copies, each an instance, named by an id of 1 to 64 characters of `A-Z a-z 0-9 . _ -` that its host gives it and keeps. `source` stays the machine's name, the axis an author reasons about, and envelope key 21 names the instance beside it. This is the second keying axis invariant 5 foresaw, taken for open machines alone: on such a binding every container of sender state (the §10.5 window or the completion records that take its place, the §10.6 buffer, a durable stream of §10.11, a request's correlation) keys on the pair, and the pair is held to the link as `source` is by invariant 10: what the link's authenticator proved under the path `<base>/sce-mesh/<version>/<machine>/<instance>` (§22.1), never what the envelope says. An envelope on the link of an instance that names another machine or instance, or none, is refused as `SourceNotLink`, and so is one that names an instance on any other link. The id is opaque: it is no key, which a credential rotates under, and no person, whom ADR 0116 keeps apart. Built in the Rust host core: the server binds an instance at the router's one lookup (§19), and an instance's host speaks as it (`Router::speak_as_instance`). The dialing side is built in the generated C++ router as well, under `receipt: transport` alone (amended by ADR 0181, decisions D2, D3 and D8): its host gives the id in `ClientHost::instance` and keeps it with the credentials of the pair, the router does not start under an id `isInstanceId` refuses, and every envelope it sends names the instance.

**Invariant 12: what a machine reads of a person comes from its own server** (Amended by ADR 0116, D1, D3 and D7). An incarnation of an instance of an open machine acts for at most one person, a delegation the server's membership store holds from the confirmation that bound it (§22.5) to the incarnation's end. What a machine reads of a person (`_x.principal`) comes from the delegation its own server holds for the link the event came on, stamped by the edge that took the event in, and from no field of an envelope: no sender writes it. A machine's own sends carry the machine, never the person it was acting for. Who did it is recorded by the platform the same way: a fact a session says into the event journal (§14.4) and an entry a host-run invocation appends to the audit log are recorded as made for the person the macrostep acts for, the one the external event that began it was said for, and a document neither writes it nor leaves it out (Rust host core: `EngineState::record_journal_entry`, `EngineState::register_invoker_for`, `sce_rust_session_store::Fact::actor`).

**Invariant 13: on a store binding the sender is the pair (machine, key), and the pair is the write's** (amended by ADR 0182, decision D4). Two keyed pools whose sessions one session store keeps send to each other over a binding of `transport: store` (§14.4, "Bound over the store"), and no envelope of it crosses a wire: an envelope is a row of the queue of the two machines, appended by the write that keeps the checkpoint of the session that sent it (§10.11, "On a store binding"). The sender of a row is the pair (machine, key), the second keying axis invariant 5 foresaw, taken here as invariant 11 takes (machine, instance) for open machines, and it is the store's, not the envelope's: the sending session is written into the row by the sender's process from the write's own session, whose lease and fence the store judged the write under, so no session can send as another and none can append for a key it does not hold. A receiving session is told the row as sent by that session, `_event.origin` `mesh://<machine>/<key>`, the key in one spelling as one path segment (RFC 3986 section 3.3: each unreserved character as it stands, every other byte `%` and two uppercase hexadecimal digits; the empty key of a pool of one is the empty segment), which a document answers with `<send targetexpr="_event.origin">` and which reaches the session it names. What a receiving session keeps of a queue is the position of the last row it took in, one per sending machine, which tells a repeat exactly whichever session of that machine sent it. The key never travels in envelope key 21, which stays an instance's. Built in the Rust host core: the router holds a send to a session of a store peer as `<machine>/<key>` (`peers::store_session`) and takes a row in as sent by it (`Router::receive_stored`).

**Wire compatibility**: `routing_id` is an optional CBOR key. Decoders MUST skip unknown keys (per §13 canonical CBOR contract), so a sender backend that has not yet been migrated emits envelopes without key 15 and peers decode correctly. The self-filter invariant above ensures that during per-backend rollout, cross-backend echo paths remain functional — unmigrated peers' envelopes are correctly passed through.

### 10.10 `OutboundBuffer` — readiness-gated outbound admit

Sibling of §10.5 `DedupRouter` and §10.6 `OrderingBuffer`. Both of those layers sit on the **inbound** path (duplicate suppression, sequence reorder); `OutboundBuffer` sits on the **outbound** path and addresses a distinct failure mode: transports whose peer may not yet be ready when `route_send` runs drop the payload silently.

**The silent-drop surface**:
- **SOME/IP**: vsomeip `app.send()` on a NOT_AVAILABLE service returns `true` and drops the payload. Pre-§10.10 the first `<send target="#peer">` on a service that has not yet been `offer_service`'d by the server is lost with **no `error.communication`** raised. The harness-level workaround (`test_mesh_someip_runtime.cpp` manually blocks on `register_availability_handler` before sending) does not generalise to production code that cannot predict peer boot order.
- **Zenoh (PUT-style only — FireForget, FieldWrite)**: `session.put` to a keyexpr with no matching subscriber is lost. Zenoh's default delivery model has no retention for publisher-first samples — a subscriber that declares after the put never observes it. GET-style patterns (RpcRequest, FieldRead) and subscribe patterns (EventSubscribe) are structurally resilient to this (GETs surface late peers via `on_drop` → §9.5 gap Z3 `RpcStatus::Unavailable`; subscribers get future samples by construction).

**The §10.10 primitive**: per-target `OutboundBuffer` instance (`sce/include/mesh/OutboundBuffer.h`), constructed by the generated `TransportRouter` with the target identifier (for the event data), a dispatch closure bound to the transport-specific send function, and the two bounds from deploy.yaml (`max_pending_per_target`, `max_age_ms`). `admit(env)` is the single entry from `route_send`:

- **Fast path** (ready && queue empty): dispatch immediately.
- **Enqueue** (not ready, or queue non-empty mid-drain): push to FIFO queue up to `max_pending_per_target`.
- **Overflow** (queue at capacity, not ready): raise `error.communication` with reason `BACKPRESSURE_DROP` (§16.7 row 9) and drop the newest envelope.
- **Drain** (`markReady`): dispatch in FIFO order, except that an envelope whose wait exceeded `max_age_ms` is dropped and raises `OUTBOUND_STALE_DROP` (§16.7 row 15) instead.

Transport readiness primitives call `markReady()` / `markNotReady()`:
- SOME/IP: `app.register_availability_handler` — installed in `init()` before `start()` so the initial NOT_AVAILABLE→AVAILABLE edge is observed. Availability is service-level, so the buffer gates **all** outbound patterns on this target.
- Zenoh: `Publisher::declare_matching_listener` on a declared publisher — observes subscribers appearing and disappearing on the publisher's keyexpr. `get_matching_status()` seeds the initial state at `init()` time. Gates **FireForget and FieldWrite only**; GET / Subscribe paths stay on the existing `send_zenoh` branch.

**FIFO guarantees**: `admit` holds the buffer mutex for the fast-path dispatch so a concurrent `markReady` drain cannot interleave with a direct-dispatch envelope. Per-target `seq_counter_{target}_` (§10.6) is stamped in the mesh-send-callback **before** `route_send` is called, so sequence numbers reflect call order regardless of whether a given envelope takes the fast path, the enqueue path, or the drain path — all three preserve per-target call-order monotonicity.

**Scope (what `OutboundBuffer` is NOT)**:
- **Not a retry layer**. A dispatcher return of `false` (transport-native send failure after readiness) is not re-enqueued. Existing error surfaces (§16.7 row 2 `SEND_FAILED`, row 3 `DELIVERY_EXHAUSTED`) cover that axis and are raised by call-sites that already exist before admit.
- **Not an overflow-policy choice**. Capacity overflow is fixed at `BACKPRESSURE_DROP` + drop-newest; `overflow: drop_oldest` is an additive grammar extension. Age, however, IS bounded — see `max_age_ms` below.
- **Not a retention store**. The buffer is router-scoped (destroyed with the `TransportRouter`); envelopes in the queue at `shutdown()` are discarded silently.
- **Not applicable to local / shm / custom_tcp targets**. Local is in-process (no readiness concern); shm pairs at ctor time; `CustomTcp::Client` has its own connect-retry semantics. The template only emits `OutboundBuffer` members for `target.state.kind in ("someip", "zenoh_keyexpr")`.

**Opt-in gate**: absent `outbound_buffer:` section on the machine ⇒ zero buffer code emitted, `route_send` arms keep the pre-§10.10 direct-dispatch shape. See §14 grammar below.

**Configuration** (per-machine):
```yaml
machines:
  brake:
    outbound_buffer:
      max_pending_per_target: 64
      max_age_ms: 2000          # optional; omit for no age bound
```

`max_pending_per_target` must be `>= MIN_OUTBOUND_BUFFER_MAX_PENDING` (1) per the `sce-build/crates/emit/src/mesh/deploy.rs` validation floor. Zero is rejected at parse time with `mesh/deploy-invalid-outbound-buffer` because a zero-capacity buffer is semantically indistinguishable from opting out.

**The section needs a binding it can gate.** Buffering is per-target and exists only for transports whose registry entry sets `TransportDescriptor::buffers_outbound` — the ones that report when a peer becomes reachable (SOME/IP's `(service, instance)` availability handler, a Zenoh publisher's matching status). A machine whose bindings are all on other transports gets the `OutboundBuffer.h` include and not one buffer member, so the same `mesh/deploy-invalid-outbound-buffer` rejects the section there too, with the buffering transports named. The test is "at least one buffered binding", not "every binding": a machine that buffers its SOME/IP target and also talks DDS is honoured in full.

**A page's machine takes no such section** (amended by ADR 0117, point 9 of the amendment of 2026-12-27). A page's node (§22.8) accepts what its machine sends into its store, with or without a network, and a person who signs out is asked about what that store holds and the server does not. An envelope in a buffer of the router would be counted by nobody, so `Page::start` refuses a machine whose peer table has one, naming the machine and the section to remove (`PageError::Buffered`). The generator cannot refuse it: a deployment does not say whether an instance runs in a page or in a native host, and a native host, whose client has no store of its own, keeps the section. There, what waits belongs to whoever it was sent for: as a person's time at the server ends or another is confirmed, what waits is let go of and told (§16.7 rows 2 and 5) and none of it is carried for whoever comes next (ADR 0117, the amendment of 2026-12-27; `docs/formal/PersonSends.tla`).

A §14.4 pool binding on a buffered transport is the converse case and rejects separately (`mesh/deploy-pool-dispatch-without-member`, §14.4) — readiness is one signal per binding and a pool has one address per member.

`max_age_ms` bounds the **other** dimension of the same hold. `max_pending_per_target` answers "how many envelopes may wait"; `max_age_ms` answers "how long may one wait and still be worth sending". They are independent because a slow peer and an absent peer produce different failures: a peer that consumes slower than the machine produces fills the queue (row 9), while a peer that is gone for a minute and then returns leaves a queue whose contents describe a world that no longer exists. At drain, an envelope whose wait exceeded the bound is dropped instead of dispatched and raises `error.communication` with reason `OUTBOUND_STALE_DROP` (§16.7 row 15) carrying both the observed `age_ms` and the declared `max_age_ms`.

The check runs at drain, not on a timer: an envelope's staleness only becomes a decision at the moment it would be sent, so a timer would add a thread to reach the same answer. Omitting the field keeps the pre-existing behaviour — the queue is bounded by count alone and a returning peer receives everything held. Zero is rejected at parse time for the same reason a zero capacity is: it would drop every buffered envelope while still reading as "buffering configured".

The value is deliberately unbounded above. A staleness horizon is a property of what the events mean — a brake command is stale in milliseconds, a configuration push is not stale in an hour — and any ceiling here would be a guess at that.

### 10.11 Checkpoint and durable receipt

**Status: built in the Rust host core.** This section is decided by `docs/adr/0045-a-saved-state-holds-its-running-children-and-a-restore-resumes-them-where-they-were.md`; its order of work step 6 landed in `sce-rust-mesh` as step 6 of `docs/adr/0107-a-server-keeps-a-durable-session-per-key-and-a-client-reaches-it-by-mesh-over-http.md` (D5, which amends this section). The checkpoint, the hold until it is durable, `RESTORED`, durable receipt with pattern 22 and the session store a server keeps checkpoints in are `backends/rust/mesh/src/checkpoint.rs`, `router.rs` and `endpoint.rs`. Amended by ADR 0109 (`docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md`), decision D10: the deploy parser reads `persistence:` and `receipt:` with the refusals below, each by a code of its own; the Rust peer table carries each binding's receipt (`peers::Receipt`), and `Machine::router` applies it to a dialing `https` binding; and the `https` binding keeps durable receipt by its own acknowledgement, a server keeping each client's outbox in its session store (below, "On the `https` binding"). A Rust host that builds its router by hand still declares the receipt of other bindings to the core itself (`Router::enable_checkpoints`, `Router::send_durably`, `Router::receive_durably`). `sce-kotlin-mesh` carries none of this yet, and every backend but Rust refuses a machine that asks for it. Amended by ADR 0114 (`docs/adr/0114-a-keyed-sessions-facts-are-kept-in-a-journal-written-with-its-state-and-a-follower-reads-them-in-an-order-that-misses-nothing.md`), decisions D1 and D4: the write that keeps a keyed session's checkpoint appends the facts the session said, and the checkpoint of a session that follows journals holds how far it took each in (below, "What the write of a checkpoint carries beside it").

**How a Rust host takes a checkpoint.** Three steps, so that the write in the middle may be as slow as its medium. Between two drives of the root the host saves the machine (its generated `save_at`) and seals each endpoint of the tree with the checkpoint's number (`Endpoint::seal`, or `Endpoint::checkpoint` for a tree of one endpoint); the envelopes the drives before produced, the replies they made and each durable receiver's mark now belong to that checkpoint. It writes the `Checkpoint` through a `CheckpointSink` (`StoreSink` over a `SessionStore` writes the document and its earliest due in one transaction, under the lease's fence). Once the write is durable it tells each endpoint (`Endpoint::durable`), which releases what that checkpoint and every one before it hold, in the order produced. A sink whose medium makes a write durable later is one whose host reports later; several checkpoints may be in flight, each released in turn. **The checkpoints of many sessions are committed together** (amended by ADR 0109, decision D15): a keyed pool hands each session's write (step 2) to a committer of its store (`sce_rust_mesh::commit::Committer`), which writes everything handed to it since its last commit in one transaction of the store (`SessionStore::write_many`), one savepoint per write, so a write whose version or fence the store refuses is answered refused and the others commit; it syncs once, and answers each write once the transaction is durable, which is when that session takes step 3. A commit starts as soon as the one before it ended and takes what arrived meanwhile, so no delay is added, unless the deployment asks for one (`sessions.commit_delay_us`, §14.4, PostgreSQL's `commit_delay`); the acknowledgements of a durable client's outbox (below, "On the `https` binding") join the same batches. The rule does not move: nothing a checkpoint holds is released, and no `200` acknowledges what it took in, before the commit that holds it is durable; what a batch shares is the cost of making it durable. A restore reads the last durable checkpoint (`checkpoint::load`), restores the machine from its `state` (the generated `restore_with`) and each endpoint (`Endpoint::restore`), which releases what the checkpoint held unreleased, queues again what the endpoint had released for the machine and the host had not applied, and raises `RESTORED` for each source §16.7 row 17 names. A Mesh request the machine had in flight is interrupted by the restore (`docs/SCE_ACCEPTED_SUBSET.md` §2.15), so no correlation is saved for it, and a causal route's state is its copy's journal's (§10.12), not the checkpoint's. The checkpoint of an instance of an open machine (ADR 0113) names each request waiting on its server by its wire `invoke_id`, and nothing more of it: the restore of an instance is a recovery, which ends the incarnation the checkpoint's contents were said under, and every envelope the checkpoint holds for the server may have left once the checkpoint was durable, so the restore ends each as a fence ends it (§16.7 row 20) and carries none of it under the next incarnation, which the instance's client joins anew.

**A write that would keep nothing new is not made** (amended by ADR 0238, order step 8, decision 18). A run that ends with its session as the store keeps it has nothing to make durable: a keyed pool compares the sealed checkpoint with what the last write of the session kept, by the digest of its text without its number, and where they are equal, no envelope is held for a peer and the write would carry nothing beside the state (`Write::keeps_the_state_alone`: no outbox entry, no fact, no observation, no envelope of a queue, no change of a published value, no entry left, no operation the session is done with, no incarnation to judge, and no note to take), it takes step 3 without step 2. The rule above holds as it is: what is released is what a restore from the durable checkpoint would find said. Three things forbid it. A save that was not answered as made leaves the pool not knowing which checkpoint the store holds, so the next run is written whatever it changed, and so is the first run after a restore. A binding with a duplicate window or a reply cache moves the checkpoint with every envelope, so a request on one is always written; the binding of §23 has neither. And an answer without a write asks no store whether the key is still this process's, so it is given only while less than nine tenths of the lease passed, by the wall clock and by the monotonic one, since the store was asked for what it last granted; past that the run is written and the fence decides. An answer to a client of §23 is never in a checkpoint: the exchange it goes back on ends with the process.

**Timers of sessions that are not loaded.** A store keeps beside each checkpoint the earliest moment the checkpoint acts on its own once restored (`Checkpoint::earliest_due`), written in the same transaction: the earliest `due` of its tree's waiting delayed sends and host-run invocations' deadlines (`SavedState::earliest_due` of the tree), and, from each endpoint section, the due of a transmission waiting out its backoff, or at once (`checkpoint::DUE_AT_ONCE`, the Unix epoch) when the section holds an envelope not yet released, an event released for the machine and not applied, or an envelope waiting for its link or its receiver's acknowledgement. It is at once too for a checkpoint whose tree holds a running call of a seam that waits (ADR 0243, D1; amended 2026-12-27): the call ended with the process that ran it and only a restore makes it again, so an index that kept its deadline, or nothing where the operation states no `within`, would leave a session killed during its call standing until then. An invocation the host runs under a type of its own counts by its deadline alone, since the host ends it by an input that loads the session. Without the endpoint's part, a process that failed after a checkpoint that delivers a session's last delayed send was durable and before the send left would leave a session that waits for nothing, and the send held by its checkpoint would never be released. A checkpoint of a quiet endpoint, as a session dropped from memory is saved, holds none of these, and an index that says "at once" for a session still in memory is passed over by the process that holds it, which reads on past as many of them as it holds. The host core's timer fires at the least of them (`checkpoint::next_wake`), and `checkpoint::wake_due` loads every session due at or before now, earliest first; a restored machine arms a send already due as due now (saved-state format 3). The send's delivery and the checkpoint that removes it from the saved state are one write: a crash before it delivers the send after the restart, under a new envelope id no peer has seen, and a crash after it finds the send gone and its envelope held by the checkpoint, which the restore releases with the id a peer that already has it drops (§10.5). So it is delivered once. A keyed pool (§14.4) reads the same index through its store but loads a due session only once it holds the session's lease, and passes over the sessions it holds in memory and those another process leases.

**What a checkpoint is.** A saved state (`docs/SCE_ACCEPTED_SUBSET.md` §2.15) holds what a session's own steps change. An endpoint's state changes with the network — an envelope admitted, a gap timed out, a resend due — on threads the machine does not own, and an endpoint lives as long as its machine name, not as long as one session. So the host core saves the two together, between two drives of a root, as one document written in one durable write: the root's saved state (the tree of sessions, format 2) and, for every machine name in that tree (the root's and each `invoked_by` child's), its endpoint section: the outbound sequence counter per target (§10.6.3), the duplicate window per sender (§10.5), the ordering state per source (`next_expected_seq` and the envelopes buffered past it, §10.6.4), the envelopes not yet released to a transport or held for a resend, each with its envelope id, sequence number and the wall-clock moment it comes due, the acknowledged marks of §10.11's durable receipt, and what the endpoint released for a session the session has not yet taken. Two documents written at two moments could disagree about an envelope and lose it without anyone being told. The checkpoint is a wire surface of its own (`sce-mesh-checkpoint`, `schemas/sce-mesh-checkpoint.v1.schema.json`), registered in `SCE_WIRE_CONTRACTS.md`; its saved tree is the saved state of format 4 that every backend writes.

**What the write of a checkpoint carries beside it** (amended by ADR 0114, decisions D1 and D4). A session of a keyed pool whose machine keeps an event journal (§14, `journal: true`) says facts with `<send type="sce:journal">` (`docs/SCE_ACCEPTED_SUBSET.md` §2.15). The engine keeps the entries in the order made, and the pool takes them after each run (`SessionMachine::take_journal`, which a generated machine answers with its `EngineState::take_journal`) and hands them to the next write of that session's checkpoint (`Write::journal`, under the machine's name; the stream is the machine and the session's key), which the store appends in the transaction that keeps the checkpoint, at positions it gives there. So an entry exists exactly when the state that said it does: a write that fails keeps the entries for the next one, a session that ends appends them by the write that removes it, one the store never held included, and a restore replays nothing, since the state is the checkpoint. A session that follows journals (§14.4, "Keyed session pool") keeps in its checkpoint, for each journal by its name, the position of the last entry it took in (`Checkpoint::followed`, the member `followed` of `sce-mesh-checkpoint`, written only for a session that follows one), written by the same write as what that entry did. A session that pulls an observed stream (amended by ADR 0243, decisions D2, D3 and D6; §14, `streams.<name>.pull`) hands the write the changes the calls of its turn read (`Write::observed`, at positions before the facts the session said), each appended once for its stream, its origin id and its version, and keeps in the checkpoint the cursor its next call reads from (`Checkpoint::pulled`, the member `pulled`, written only for a session a page moved): the changes and the cursor past them are one durable write. A session that says a stream (amended by ADR 0238, order step 8; §14, `streams.<name>.inbound`) hands the write each observation its document said, a `<send type="sce:journal">` with `sce:origin` and `sce:version`, the same way and with no cursor: the pool names the stream to the machine's endpoint (`Endpoint::observe_into`, from `Sessions::observes` of its peer table) before the machine's first step, and an observation said again of a version is the entry the stream holds. And the write of a session whose calls are made for the entries it takes names each entry the session left (`Write::left`), whose kept requests the store deletes with it. A session that says a person stands no more (amended by ADR 0238, order step 8, item 14; `docs/SCE_ACCEPTED_SUBSET.md` §2.15, `<send type="sce:revocation">`) hands the write the person's issuer and subject (`Write::revoked`, from `Endpoint::take_revoked`), and the delegation of every incarnation that acts for them, of whichever open machine of the store, ends in that transaction before any moment a clock can read: from then on an exchange under it is fenced and a write made under it is refused, and `Pool::end_members` lets its member go as one whose `until` passed.

**A session whose tables are kept by their rows** (amended by ADR 0249, decisions D1 to D5). A keyed pool may keep the `map` and `set` variables of its session machine as rows of the store and not in the checkpoint, so that a write carries the rows the run moved and not the whole tables. The checkpoint of such a session is of format 2: its state holds none of those variables, and its member `tables` names each with the number of its rows, one that has none included. The rows are written by the same write as the checkpoint (`Write::tables`), a row's key and value being the JSON texts of what the saved state of a session kept whole holds the entry as, and `checkpoint::load` reads both in one transaction of the store and puts the rows, in the order of their places, together into the state again: a restore, an upgrade by a migration included, is then the restore of a session kept whole. A load refuses rows that are not the ones the checkpoint names. A pool that finds a session in the other form restores it, and its next write leaves it in its own.

**What a subscriber holds of a value is kept with what its machine did with it** (amended by ADR 0152, decision D7). A machine that subscribes to values a server publishes (§22.3) holds, per subscription, a cursor and the rows of the value at it, and is told `field.notify.<value>` from them. Its link tells the endpoint the whole of what it holds after each step that moved it (`LinkEvent::ValuesHeld`, after the `Notified` and `Unsubscribed` of that step), the endpoint keeps the last one per peer (`Endpoint::peer_values_held`), and the next checkpoint writes it in the endpoint's section as `values` (written only when the machine holds one): so the values a response moved, their cursors and the events the machine took from them are one durable write. A restore puts it back (`Endpoint::values_held`), and the host gives it to the link it starts for that peer (`ClientSettings::values`), which names those subscriptions and cursors from its first request: what a subscription is owed is read from its cursor and the value's changelog alone (D3), so the link is owed the change since, under a new incarnation too, and a cursor below the server's floor is given one reset. A restored machine does not send `event.subscribe.<value>` again, so a host that starts the link without it holds no subscription. Where the instance acts for a person, what it subscribed to for them ends with them, and a machine that runs on is told of each subscription as of any that ended (row 2 of §16.7; amended by ADR 0152, item 24 of its decisions while building), so that it asks anew for whoever comes next.

**What a checkpoint never holds.** Keys, credentials and trust state (the device keys, the group state and the logs `docs/adr/0034-a-shared-list-is-held-by-its-members-and-the-hub-only-relays.md` keeps in the host) are the host's: a checkpoint is plain JSON a host may store anywhere, and trust state only moves forward. A host stores the checkpoint encrypted at rest under its own key, since the saved state holds a document's values in the clear. The `routing_id` (§10.9 invariant 1) is generated by the restored router, presence is declared again when a restored session attaches, and a Mesh request in flight is interrupted, as §2.15 decides for every session.

**Which machines are checkpointed.** A top-level machine says so in deploy.yaml, `persistence: checkpoint` (§14), and its `invoked_by` children are checkpointed with it. The store is the host's; the declaration is the deployment's, because durable receipt below is a promise between two machines the build checks only if it sees both.

**An envelope leaves only after the checkpoint that produced it is durable.** A host core that checkpoints a root holds the envelopes a drive produced, takes the checkpoint, and releases them to the transports when the host reports the checkpoint durable; one checkpoint may cover several drives, delaying their envelopes by as much. A restore resumes from the last durable checkpoint and releases what it holds with the saved ids and sequence numbers, which a peer that already has them drops (§10.5, §10.6.4). So a peer never holds an envelope the restored tree does not know it sent, and a restored endpoint never stamps a sequence number a peer has seen; this answers, for a checkpointed machine, the stream that starts over when a process does, without the `(source, routing_id)` keying §10.9 invariant 5 keeps closed. A core that does not checkpoint sends at once, as today.

**Two receipt guarantees, chosen per binding.** Both are SCE's, and which one a binding gets is a deployment choice (§5: QoS lives in deploy.yaml, per binding, and the same document runs under either):

- **`receipt: transport`** (the default, no setting): §10.4's contract, "successful receipt or an `error.communication` event". A transport meets it up to the receiving process; an envelope admitted after the last durable checkpoint is lost with the process, and its sender is not told. A restored endpoint therefore says that it may have happened: §16.7 row 17, `RESTORED`, once per peer source in each restored session that holds state for it, so a document that keeps a shared state asks again. An `https` client of a machine that checkpoints is no such source, under either receipt (amended by ADR 0107, decision D5, 2026-12-25): its server answers an exchange `200` only once a durable checkpoint holds what the exchange carried (§22.8), so what the process lost was never acknowledged, and the client sends it again or is told that it did not arrive. A checkpoint taken after the core stopped admitting (an orderly shutdown, links closed first) is marked `clean`, and its restore raises nothing.
- **`receipt: durable`** (opt-in per binding): the receiver acknowledges an envelope on the wire only once a durable checkpoint holds it, and the sender keeps the envelope, sending it again, until that acknowledgement arrives. Nothing the receiver was sent is lost across a crash and a restore of either side, and a source whose every route to a restored machine is durable gets no `RESTORED`.

Both exist because the domains this specification serves need both: deadline-bound and loss-tolerant traffic (a brake command stale in milliseconds, a sample the next one replaces, a game state update) must not pay a durable write and a round trip per envelope, and traffic with no recovery of its own must not have to carry an acknowledgement protocol in its documents. A protocol that recovers by itself may use either.

**The settings.** `receipt:` sits on the binding beside `ordering:` and `codec:`, the keys the Mesh core realises itself, not under `qos:`, which is passed through to the transport. As with `ordering:`, the binding says whether and an optional per-machine block says how: `receipt: { window, retry_ms }`, both required when the block is present, `window` the envelopes held unacknowledged per target (at least 1, default 256) and `retry_ms` how long a held envelope waits for its acknowledgement before it is sent again (at least 1, default 1000). A durable binding needs `persistence: checkpoint` on the machine that sends over it and on the machine it reaches (for an `invoked_by` child, the top-level machine whose tree holds it).

**Native durability does not stand in for it.** No in-tree transport acknowledges against the receiver's checkpoint: DDS durability (`TRANSIENT_LOCAL`, `PERSISTENT`) and Zenoh storages keep samples for a reader that joins late; TCP and a WebSocket acknowledge what the receiving kernel has. Those settings stay with the transport and compose with `receipt: durable` independently. The transport registry (§10.4.2) gains two fields with the build step: whether a transport acknowledges against the receiver's checkpoint itself (none does), and whether it can carry an acknowledgement back to the one sender (CAN cannot, for the reason it cannot carry a per-receiver sequence).

**On the wire.** A durable binding stamps `sequence_no` (key 14) on every envelope, whatever `ordering:` says, a reply included (the exemption of `RpcReply` and `FieldNotify` in §10.6.3 and §10.6.4 is for a binding without durable receipt); the key and the per-target counter exist, and only the rule for when the key is stamped widens. The acknowledgement is pattern `DurableReceipt = 22` (§13), receiver to sender: a fresh `id`, `source` the receiver's name, `type` the empty text, `datacontenttype` `None`, `data` empty, `routing_id` as on every envelope, and `sequence_no` the acknowledged mark — every envelope of the stream from the addressee to `source` numbered at most it is held by a durable checkpoint of `source`. It is cumulative (a lost acknowledgement is repaired by the next) and idempotent (it needs no acknowledgement, sequence number or duplicate suppression of its own). A receiver knows which of its streams are durable from the deploy, as it knows which are ordered, so no envelope carries a flag asking for it. No CBOR key is added.

**How it composes.**

- **With the checkpoint rule.** On the sender two holds follow one another: until the checkpoint that holds the drive that produced an envelope is durable, then, once sent, until a `DurableReceipt` covers it. Every held envelope is in the sender's endpoint section, so a restored sender sends again exactly what was not acknowledged.
- **On the receiver.** Per durable source the endpoint keeps `held`, the highest sequence number below which every envelope has been admitted, and `durable`, the value `held` had at the last durable checkpoint, which the checkpoint saves. When the host reports a checkpoint durable the endpoint acknowledges each durable source whose mark moved; an acknowledgement reports a checkpoint already durable, so it waits for none. A restored receiver goes back to its saved `durable`, and what it admitted after it is sent again by senders that still hold it.
- **With duplicate suppression.** On a durable stream a duplicate is told by its sequence number, exactly and without a window: one at most `held` is dropped and answered with the current acknowledgement, so a sender whose acknowledgement was lost is answered. The §10.5 window still runs.
- **With ordering.** Under `ordering: required` the §10.6.4 buffer releases a durable stream in order but never fast-forwards past a gap: the missing envelope is still held by its sender and will come, so `ORDERING_GAP` is not raised on a durable stream. Under `ordering: none` envelopes are released as they arrive and `held` counts the contiguous prefix.
- **With resends and readiness.** A held envelope is sent again, with its id, sequence number and data, after `retry_ms` without an acknowledgement and at once on each readiness edge of the link (§10.10). An admit while `window` envelopes are held is refused as `BACKPRESSURE_DROP` (§16.7 row 9): a send that was never accepted is told, and nothing accepted is dropped. The §10.10 age bound does not apply to a durable binding's envelopes. A peer that is gone is reported as `PEER_PARTITIONED`, and what is held for it stays held.
- **With a refusal for good** (amended by ADR 0181, decision D13). A held envelope its peer refused by a status the same envelope sent again does not change (§22.4) is a dead letter: the sender holds it no more and raises its row once, §16.7 row 3 counted on from its attempts under the binding's retry policy, row 2 without one. The row and the envelope's leaving are in the same checkpoint, so a restore from it neither sends the envelope nor raises the row again, and a restore from one sealed before the refusal sends the envelope once more, whose refusal is then the one row of that history. A browser node's store lets such an envelope go before the node tells its page.

**Which cores carry it.** The host cores of §19: `sce-rust-mesh` over `wss` and `zenoh_inbox`, `sce-kotlin-mesh` over `wss`. The Rust core carries it now, in the core and so over every binding it has (a binding moves bytes and readiness, and the core does the rest): the sender keeps each envelope from its release until a `DurableReceipt` covers it, sends it again after `retry_ms` and on each readiness edge, refuses an admit past `window`, and a transmission of it that fails is neither retried by the binding's retry policy nor given up, unless its peer refused it for good, which makes it a dead letter; the receiver drops a repeat by its sequence number, never times out a gap, and acknowledges when a checkpoint becomes durable. A lost link is told as it is on any binding (row 1) while what is held stays held. The Kotlin core does not carry it yet. The build refuses a durable binding, and `persistence: checkpoint`, on a machine whose backend's core keeps neither: every backend but Rust's host core, the generated C++ `TransportRouter` among them, whose `https` client holds no envelope for a checkpoint (`mesh/codegen-durable-receipt-unsupported`, ADR 0109 D0). Every transport that reaches a core that keeps it (`wss`, `zenoh_inbox`, `https`) carries the acknowledgement back, so a transport that cannot (CAN) never reaches one: it is refused as a transport the host core does not serve. A host that runs its own router is told by the peer table which bindings are durable. The build also refuses a durable binding one of whose machines is not checkpointed (`mesh/deploy-receipt-without-persistence`; a machine is checkpointed when it declares `persistence: checkpoint`, is a keyed pool, whose sessions are kept as their checkpoints, or is held in the tree of one that is), a `receipt:` machine block with no durable binding or a field below 1 (`mesh/deploy-invalid-receipt`), and `persistence: checkpoint` on a machine whose document has no saved state (`mesh/codegen-persistence-without-saved-state`).

**On the `https` binding** (amended by ADR 0109, decision D10). The binding acknowledges by its own header and status, so no `DurableReceipt` envelope (pattern 22) is sent on it; durable receipt is that acknowledgement under §10.11's rule.

- **The accepting side keeps an outbox.** What a session sends a client whose binding is durable is appended to the client's outbox in the server's session store by the same transaction that writes the session's checkpoint (`SessionStore::write`, a transactional outbox): either both are durable or neither, and once they are, the session holds nothing for the client and may be quiet and dropped. The server's mailbox of the client is a cache of the outbox (§22.3), and `Sce-Mesh-Ack` deletes in the store what it covers. A restart keeps the outbox, its incarnation and its next number.
- **`mailbox` is the durable window.** A send admitted while the client's outbox and what the sessions produced for it and no write appended yet hold `mailbox` envelopes is refused at admit as `BACKPRESSURE_DROP` (§16.7 row 9), as `window` refuses one on any durable binding: a send that was never accepted is told, and nothing accepted is dropped. The keyed pool counts each client's entries across its sessions, a place taken at admit and given back at the acknowledgement.
- **An entry is kept `retain_ms`** (default thirty days, at least `absence_ms`): an older one is deleted, told to the host, and raised in the session that sent it at its next run as `OUTBOUND_STALE_DROP` (§16.7 row 15, `max_age_ms` the `retain_ms` it outlived), through a note the store writes for that session in the expiry's transaction and the session's next write takes.
- **The dialing side under `persistence: checkpoint`** names in `Sce-Mesh-Ack` only numbers a durable checkpoint of its own holds, and keeps an envelope it sent in its checkpoint until a `200` carried it, the server answering `200` only once a durable checkpoint of its own holds what the exchange carried (§22.8).

**On a store binding** (amended by ADR 0182, decisions D2, D3, D5 and D6). Two keyed pools whose sessions one session store keeps send to each other through it (`transport: store`, §14.4, "Bound over the store"). The binding has no receipt of the router's, no `DurableReceipt`, no sequence number and no resend: its receipt is the store's, durable by construction, and `receipt:` is not read on it.

- **Sending is an append.** What a session sends a peer bound over the store is held, under the session it is for, until the write that keeps the checkpoint holding the macrostep that sent it, which appends it to the queue of the two machines (`Write::queue`, beside the outbox appends and the facts) in its transaction, at a position the store gives; it is never released to a transport, and a write the lease's fence refuses appends nothing. The session it is for is the one its target's origin names (`mesh://<peer>/<key>`, §10.9 invariant 13), or else the one the receiving pool's `key_from` reads from the envelope, by the function that pool reads a received envelope's key with; a send that names no session is refused at admit, as §16.7 row 2 with the reason, and takes no place in the window.
- **Receiving keeps its position with its effect.** The receiving pool reads each queue it is bound by in position order, up to the horizon, and hands each envelope to the session its row names. The session keeps in its checkpoint, by the sending machine, the position of the last envelope of each queue it took in (`queues`), written with what that envelope did, and drops one at or below it as a repeat: exactly, with no window, so the §10.5 window does not run on the binding. So a restore loses nothing a peer sent over the store: a row the lost run took in stays in the queue, above the reader's mark, and is handed to the restored session again, whose checkpoint does not hold its position; such a restore tells that peer no `RESTORED` (§16.7 row 17; amended 2026-12-20). The rest is the event journal's reader (§14.4, "The event journal"): the reader's mark, a key's order, a key another process holds, the stops, and a row deleted once the mark passes it.
- **The window is the queue's.** `window` (default 1024) bounds what one process counts of the queue: its depth as last read, what its writes appended since, and what its sessions produced for it that no write appended yet. A send admitted at the bound is refused at admit as `BACKPRESSURE_DROP` (§16.7 row 9), and nothing accepted is dropped. A place comes back once the reader's mark passes its envelope, or when the session that held it was dropped before a write appended it. What another process reserved and has not appended is not seen, so a queue holds at most `window` times the processes that send on it.
- **An envelope the receiver refuses goes back as a notice** (amended by ADR 0116, "Amendment of 2026-12-25"). Where the receiving pool reads a position of its journals from what it is sent (`sessions.position_from`, §14.4), the position of an envelope of the queue is judged when the envelope is handed to its session. One the pool's reader will pass is waited for in the session's inbox, the later envelopes of the queue behind it. One that will not come (above the journal's horizon, no position, or read by a pool given no journal) is taken in by its session as any envelope is, the session's position of the queue passing it and its document told nothing, and the same write appends a notice to the queue back, for the session that sent it: a `SendRefused` envelope (§13), which raises §16.7 row 21 there and is never judged itself. A notice is admitted while the queue it goes through counts fewer than twice its `window`, so two machines whose windows are full of what the other refuses still tell each other; without a place, and while the store does not answer the journal's horizon, the envelope stays in its queue and is judged again at the next reading, a later one of its session behind it. A refused envelope gives its place in the sender's window back as one taken in does.
- **A held request is not carried.** A request that waits for its reply (`<invoke type="sce:mesh-rpc">`) reached over a store binding is refused when the machine is generated (`mesh/topology-request-over-one-way-binding`): its correlation would live in a router's memory and end at a restore. For the same reason the binding takes no `deadline_ms:` (`mesh/deploy-deadline-on-one-way-binding`, §9.5). A command between pools is a `<send>`, and its result a later send to `_event.origin`.

**An open machine's members** (amended by ADR 0113, decisions D4 and D5). A server that binds the instances of an open machine keeps their membership in the store that keeps its sessions (`MembershipStore`; the reference `SqliteStore`, sealed under `Sealed`), so that a write made under an incarnation is judged in its own transaction. The write that keeps a session's checkpoint names every incarnation the run it holds was made under (`Write::under`), and is refused whole, writing nothing, when the store no longer holds one (`Conflict::Incarnation`): the session is let go and restored from what the store keeps, the facts its run said dropped with it (ADR 0114, D1), and an envelope its restored session finds fenced is answered `412` (§22.4). The completion records of §10.5 are in the checkpoint with the mark the store held, so a restore drops them only by the store's mark. An instance whose binding is durable has an outbox of its own, named by the pair, with the binding's window (`mailbox`) and `retain_ms`, and a member's records, window and outbox end with its lease (`Pool::end_members`): what the outbox still owes is let go as `retain_ms` lets an entry go, each told to the session that sent it as §16.7 row 15, and the outbox is closed, so the instance's next incarnation is handed nothing the one before was owed; the store does so in the write that removes the member (`Ended::undelivered`; amended 2026-12-27), so an instance confirmed again right after it loses nothing of its own. An incarnation that a later one replaces before its lease ended has its outbox ended the same way by the write that confirms the later one (`MembershipStore::admit`; amended 2026-12-27), so nothing stands between the two that a sweep has still to do. What a session sends an instance after that, before it is told, names the incarnation the session knew (`Append::under`): the write appends none that names one the store no longer holds, keeps a note of it for the session as of an entry let go, and the session is told in the same run (amended 2026-12-27; ADR 0116 D1). It names as well for whom the address it was sent to was given, where the instances act for persons (`Append::addressed`): the member holds the tag of its person, the write appends only what is for whoever stands there, and the rest is noted and told alike. The tag is made under a secret of 32 bytes the store keeps (`MembershipStore::keep_address_secret`), and the write that first keeps one ends every member (amended 2026-12-28; ADR 0116). A checkpoint keeps with each envelope to an instance for whom it was addressed (`for`: `incarnation` for one that answers what the incarnation itself sent, `nobody`, or the tag); one of an earlier build says it of none, and such an envelope is refused as it leaves.

### 10.12 Causal delivery

**Status: all four Mesh cores carry it.** Rust: `backends/rust/mesh/src/causal.rs`, routed by `router.rs` (ADR 0085, Landing order step 3b). C++: `sce/include/mesh/CausalLayer.h` and `CausalRoute.h`, the rule through `sce/src/mesh/CausalRules.cpp`, routed by the generated `TransportRouter` on every transport it serves, `local`, `shm`, `someip`, `zenoh_keyexpr`, `custom_tcp` and `dds` (step 3c). Kotlin: `backends/kotlin/mesh/src/commonMain/kotlin/com/sce/mesh/Causal.kt`, routed by `Router.kt` (step 3d). Swift: `backends/swift/mesh/Sources/SceMesh/Causal.swift`, routed by `Router.swift` (step 3e). Go, Python and C11 have no Mesh emitter, and a deploy build for one of them is refused whole (`mesh/codegen-unsupported-language`), so every build that emits a causal binding routes it; none ignores the setting.

**The C++ router, transport by transport.** The route is a layer above the transport, and each transport the C++ router serves carries it: the route's vector (pattern 23), the originals a repair sends again and every envelope of the binding's peer reach the peer's route before its engine. `custom_tcp` and `dds` carry each envelope as it is, and their inbound ends dispatch through the router. `zenoh_keyexpr` puts the vector on the binding's own key, as it puts a change. `someip` addresses a message by the method its service interface gives a name, and the vector carries no event of the document, so the binding's `events:` table declares the vector's method under the reserved name `mesh.causal_vector`, resolved against `vsomeip.json` like every event; the receiving machine's server serves the same name; a causal SOME/IP binding without it is refused as a missing binding field. On a SOME/IP pool binding (`instances:` with `instance_from:`, §14.4) a change goes to the instance its `<param>` names, as any send does, while the vector goes to the instance of every view member the pool reaches: the one instance that member's machine serves (its `server:` `instances:`), which must be one of the pool's. The originals that answer a vector go to the instance of the machine that sent the vector alone, found by the vector's `source` in the pool's table of members, machines and instances (`sendCausalTo`); on every other transport the answer goes the binding's one way, to the machine the binding targets, which is the only machine whose envelopes the binding's route takes, and a machine the binding does not target is sent nothing. A view member the deploy cannot place so (no SOME/IP `server:`, more than one instance, or one outside the pool), or a pool none of whose instances the view names, is refused as `mesh/deploy-delivery-conflict`. `local` writes only through the peer's router (`linkTo`), never into the engine's queue. `shm` peers each drain the channel the other creates for its binding back, through the router (`pumpCausalShm`), and the two bindings declare one `shm_arena_bytes` and `shm_ring_capacity`, which the deploy holds them to. The generated router's host calls are `startCausal`, `takeCausalVerdicts`, `causalCommitted`, `causalTick` on a timer and `causalLinkBack` when a link comes back. The C++ router delivers an envelope of the binding's peer, the machine the binding targets, to the binding's route, so each member of a C++ group binds the others it reads.

**What a host does.** The Rust peer table carries the binding's group (`PeerConfig::causal`). The host starts the peer's layer with the incarnation it read from the copy's journal, or a new one, the log's room and the period of its vector (`Router::start_causal`). A send to the peer is offered and answered `Accepted(dot)` or `Refused(reason)` (`Effect::Accepted`, `Effect::Refused`; the endpoint queues them as verdicts); the host records an accepted change with its dot in the journal and then reports it committed (`Router::committed`), which releases it. The core asks for this copy's vector when the peer's link comes back and on the period (`Effect::AnnounceDue`), and the host draws its envelope id (`Router::announce`; the endpoint does both). The answer to a vector goes to the one member that sent it (`Effect::TransmitTo`, naming the binding and that member's machine, the vector's `source`): the endpoint hands it to `Transport::transmit_to`, and neither retries it nor raises its loss, since the next vector asks again. The method has no default, on any core, and every transport reaches the member alone: the Zenoh binding puts the answer on the member's own inbox under the group's name, which the member reads as the group, and a WebSocket or HTTPS link to the group's relay carries it in a link frame that names the member (§18.2, §22.2), which the relay forwards over that member's link and no other (ADR 0085, section 3.4). The Kotlin and Swift cores have the same shape under their own names: the peer table's `PeerConfig.causal`, and `Router.startCausal`, `committed` and `announce`, with the effects `Accepted`, `Refused` and `AnnounceDue` (Swift: `.accepted`, `.refused`, `.announceDue`). Decided by ADR 0085, sections 3, 3.2, 3.3 and 4.2, which this section states as the Mesh core realises it.

**What it is.** A binding with `delivery: causal` is a causal broadcast group: every member sends its changes to the route and reads the route, and every member delivers each change exactly once, and only after every change its sender had delivered when it sent it (Birman and Joseph, 1987; Birman, Schiper and Stephenson, 1991). This is the delivery an operation-based replicated object assumes of the layer below it, so a document built on one is given whole, causally ready changes, once each.

**The settings.** The binding names its group and the group's initial view, epoch 0:

```yaml
bindings:
  "#people":
    transport: wss
    delivery: causal
    group:
      name: people
      view: [phone/phone_list, laptop/laptop_list, tablet/tablet_list]
```

Each entry of `view` names one instance the deploy declares, `<device>/<machine>`. A machine name is one entry of the whole deploy (it names the receiver, the `#X` route and the generated namespace; one machine under two devices is refused as `mesh/deploy-duplicate-machine`), so the copies of one document are machines of their own, each named apart and each with the same `source:` (above, `phone_list`, `laptop_list` and `tablet_list` from `list.scxml`). The view holds this instance, names each instance once, holds 1 to 64 of them (the bound of the envelope's vector), and is the same on every binding that names the group. `group:` is the binding's own key; `members:` keeps its one meaning (§14.4). One delivery rule per binding: a causal route's vectors drop a duplicate exactly and order causally, so its dedup window (§10.5) and sequence buffer (§10.6) are off (the build's `needs_dedup` and `needs_ordering` are false for it), `ordering:` beside `delivery: causal` is refused, and so is a machine's `dedup:` section when every binding it would reach is causal, which would read as configured and filter nothing. `deadline_ms:` (§9.5) bounds a request that waits for its reply, and a causal binding holds none ("What it does not carry", below), so it is refused too, as `mesh/deploy-deadline-on-one-way-binding`: remove the key. A `group:` without `delivery: causal`, a causal binding without `group:`, and a view that breaks its rules are refused too, all as `mesh/deploy-delivery-conflict`.

**The author, the dot and the tag.** The author of a change is a replica: one incarnation of one member, identified by a 16-byte UUID v7 drawn when the incarnation begins and kept in the copy's journal (§10.9 invariant 9). A change's dot is `(replica, seq)`, `seq` its number among that replica's changes, from 1 with no gap. Every tagged envelope carries the view's epoch (key 19, `causal_epoch`) and a vector (key 20, `causal_vector`) of `{hi, lo, seq}` entries, the replica as its two big-endian halves: the sender's own entry first, which on a change is the change's dot, then the sender's delivered vector, the change's causal context. The vector is a bounded list of records in the envelope's own CBOR map (`sce:std/mesh/causal_entry`), at most one entry per replica of the view.

**The rule.** For a copy whose delivered vector is `D`, a change tagged `(a, s)` with context `C` is dropped when `s <= D[a]`, delivered when `s = D[a] + 1` and `C[b] <= D[b]` for every other author `b` (and `D[a]` becomes `s`), and held otherwise until it is deliverable. Delivering a change delivers every held change that then follows. The rule is the standard algorithm `sce:std/mesh/causal_admit`; the merge of two vectors is `causal_raise`, whether a vector lacks a change `causal_lacks`, and the stable cut `causal_cut`, each generated for every language as the rules of §10.5 and §10.6 are.

**The source's own change: offer and verdict.** The core answers a change its copy offers with `Accepted(dot)`, the dot it tagged the change with, or `Refused(reason)`: a log with no room left for a change not yet stable refuses it as `noRoomForHistory`, and a refused change takes no number. An accepted change counts as delivered at the source when it is tagged. The host records it with its dot in the copy's journal, and the core releases it to no peer before that record is committed (ADR 0093, section 1.3), so a crash between the tag and the commit loses a number no peer has seen.

**Incarnations.** A restart reads the replica identity and the delivered vector, its own highest number among them, from the journal and continues after it. A copy that cannot know its highest number (restored from an older save, or set up again from its seed) begins a new incarnation with a new replica identity; it never asks its peers, since the change with the highest number may be held only by a member that is offline, and a number used twice would name two changes by one dot.

**The view.** Membership is a numbered view `(epoch, members)`; the deploy gives epoch 0, the only view until view changes land (ADR 0085, Landing order step 7). Each member is held by one replica at a time, the first that presents itself for it. An envelope of another epoch, or by a replica the view does not hold (a second incarnation of a member, until step 7), is not delivered and is raised as §16.7 row 18, `CAUSAL_VIEW_MISMATCH`. A copy restored from an older save is therefore cut off from its group until view changes land, and its old incarnation's column holds the stable cut where it stopped; a deployment plans for that.

**Repair, not skipping.** A causal route has no gap timeout: §10.6's fast-forward drops a gap, which would lose a change for good. Each member sends its `causalVector` (pattern 23: its epoch and its delivered vector, its own entry first) on a period and whenever a link comes back; the member the vector names as its repair partner (key 22), and no other, answers it with every change of its log the vector lacks, as the original envelopes with their tags intact, sent to the vector's sender alone (pull anti-entropy with a named partner, Demers et al. 1987; ADR 0085, section 3.4). A vector names the member after the one its sender's previous vector named, in replica-identity order and cyclically, among the members its sender has heard from (`sce:std/mesh/causal_partner`), so every member is asked within n - 1 vectors and a broken link to one partner delays a repair without blocking it; a vector sent before its sender has heard from any member names none and is a mark alone. Every receiver answering every vector to the group would cost a lacked change up to (n - 1)^2 copies a vector, the implosion of reliable multicast; one partner answering its sender costs one. The same message is the member's mark: the receiver records it as that member's latest known vector, so a member that has not written still moves the stable cut. It never reaches an engine.

**Retention and the stable cut.** The core keeps every change it sent and every change it delivered until the stable cut passes it, to answer repairs, and drops it there. The cut is the pointwise minimum, over the members of the current view, of the latest delivered vector known from each: from the contexts of its changes, from its `causalVector`, and the copy's own for itself. A member not heard from holds its column of the cut at 0. A change the cut covers is delivered at every member, so no repair can ask for it.

**What it does not carry.** A request that waits for its reply (`<invoke type="sce:mesh-rpc">`, §9.5) whose target is a causal binding, or an `srcexpr` that may name one, is refused when the machine is generated, for every backend (`mesh/topology-request-over-one-way-binding`; ADR 0182, decision D5): every member is delivered what is sent on the route, so no one of them is the responder. A document asks the group with a `<send>` of an event of its own, and takes the answer as a later `<send>` of a member to the group, the data of both naming the question; or the deployment binds the one machine that answers without `delivery: causal`.

**What it does not do.** It orders within one route; nothing orders a change of one causal route after a change of another. Fragmentation of an envelope larger than a transport's frame is the transport's, below this layer (ADR 0085, section 5).

---

## 11. Performance Characteristics

All performance numbers below are **estimates based on architectural analysis, not measured benchmarks**. Actual performance will be validated during implementation. Numbers are presented as ranges (best case — worst case) rather than single optimistic values.

### 11.1 AOT State Machine Cost (Local, No Transport)

These numbers represent the pure state machine transition cost, **excluding** transport, serialization, and discovery overhead.

| Operation | Best Case | Worst Case | Notes |
|-----------|-----------|------------|-------|
| Single transition (switch/case) | 1 ns | 20 ns | Worst: cache miss on cold path |
| Data model update | 10 ns | 200 ns | Worst: complex expression eval |
| Internal event emit | 20 ns | 500 ns | Worst: queue contention |
| **Total per transition (local)** | **30 ns** | **720 ns** | |

### 11.2 Transport Overhead (Added to Local Cost)

Since transport code is generated as direct API calls (no runtime abstraction layer), the overhead is the transport library's native cost only — no vtable dispatch, no routing map lookup, no type erasure.

| Transport | Best Case | Worst Case | Mesh Abstraction Overhead | Notes |
|-----------|-----------|------------|--------------------------|-------|
| Direct call (same process) | 0 ns | 0 ns | **0 ns** (inlined away) | Codegen emits direct function call |
| Shared memory | 100 ns | 5 us | **0 ns** | Generated code calls shm_write directly |
| SOME/IP (same network) | 50 us | 2 ms | **0 ns** | Generated code calls vsomeip::send directly |
| DDS (same network) | 50 us | 2 ms | **0 ns** | Generated code calls dds_write with native QoS |
| CAN bus | 100 us | 10 ms | **0 ns** | Generated code calls SocketCAN write directly |
| gRPC (WAN) | 1 ms | 100 ms | **0 ns** | Generated code calls gRPC stub directly |

The "Mesh Abstraction Overhead" column is always 0 because there is no runtime abstraction — sce-build generates code that calls each transport's native API as if hand-written. The only overhead compared to hand-written transport code is the routing dispatch (constexpr if-chain), which the compiler eliminates for single-target cases.

### 11.3 Throughput at 60Hz Game Tick (16.6ms)

Based on **local transitions only** (no transport). Real throughput depends on ratio of local vs remote events.

| Configuration | Transitions/tick (best) | Transitions/tick (worst) |
|--------------|------------------------|--------------------------|
| Single core | ~550,000 | ~23,000 |
| 8 workers | ~4,400,000 | ~184,000 |

### 11.4 Memory per Instance

| Component | Minimum | Typical | Maximum |
|-----------|---------|---------|---------|
| State enum | 1 byte | 2 bytes | 4 bytes |
| Data model | 0 bytes | 64 bytes | 4 KB (complex models) |
| Event queue pointer | 8 bytes | 8 bytes | 8 bytes |
| Dedup tracking (if enabled) | 0 bytes | 0 bytes | 16 bytes per source |
| **Total per entity** | **9 bytes** | **74 bytes** | **~4 KB** |

### 11.5 Interpreter vs AOT Comparison

| Metric | Interpreter | AOT |
|--------|-------------|-----|
| XML parsing | Every load | Build-time only (zero at runtime) |
| Transition cost | 1-10 us | 30-720 ns (10-100x faster) |
| Memory per instance | Several KB (tree structure) | 9 bytes - 4 KB (enum + data) |
| Cache efficiency | Low (pointer chasing) | High (contiguous memory) |
| SIMD potential | No | Yes (batch processing) |
| Branch prediction | Low (indirect calls) | High (static branches) |

---

## 12. Example: Same SCXML, Three Domains

```xml
<!-- door_controller.scxml -->
<scxml name="door">
  <state id="closed">
    <transition event="open.request" target="opening"/>
  </state>
  <state id="opening">
    <onentry>
      <send event="motor.run" target="#actuator"/>
    </onentry>
    <transition event="sensor.fully_open" target="open"/>
    <transition event="error.obstruction" target="closing"/>
  </state>
  <state id="open">
    <transition event="close.request" target="closing"/>
  </state>
  <state id="closing">
    <onentry>
      <send event="motor.reverse" target="#actuator"/>
    </onentry>
    <transition event="sensor.fully_closed" target="closed"/>
  </state>
</scxml>
```

The same SCXML generates different transport code depending on deploy.yaml:

| Domain | deploy.yaml scheduler | deploy.yaml transport | Generated `send_to_actuator()` calls |
|--------|----------------------|----------------------|--------------------------------------|
| Game (dungeon door) | `game_loop` (60Hz) | `udp` | `sendto(udp_socket_, ...)` |
| Vehicle (car door) | `real_time` (10ms) | `can` | `write(can_socket_, &frame, ...)` |
| Simulator | `event_driven` | `local` | `actuator_sm.processEvent(...)` (inlined) |

**The SCXML is identical across all three. Only deploy.yaml changes.**

---

## 13. Roadmap

**Scope commitment**: Phase 1-2 are complete. Phase 3-5 are directional plans refined after Phase 2 delivery.

### Phase 1: Codegen Infrastructure + Local Transport — COMPLETE

`--deploy` CLI option, deploy.yaml parser (serde_yaml), topology analyzer, `local_transport` template, `SchedulerConcepts.h` (TickScheduling/EventDrivenScheduling C++20 concepts with C++17 fallback), `EventQueueBridge.h` (lock-free MPSC, Vyukov algorithm). Build-time topology completeness and event coverage validation. Verification: single-process tests pass unchanged with `--deploy` codegen path.

### Phase 2: Shared Memory Transport — COMPLETE

`shm_transport` template (POSIX `shm_open`/`mmap`), `ShmChannel` with placement-new EventQueueBridge in shared memory, ready-flag handshake for any-order startup. Build-time event coverage enforcement (`UncoveredEvents` error — eliminates silently-broken-hooks pattern). Verification: two processes on same machine communicating via SCXML through generated SHM code, SCXML documents unchanged. QoS consistency check deferred to Phase 3.

### Phase 3: Vehicle Network Transport Templates + Communication Patterns — COMPLETE

Transport templates for real-world middleware. Each template generates code that calls the protocol's native API directly, preserving all protocol-specific features.

#### Status: All Patterns Realized (2026-04-16)

Section 8.1 defines 7 `CommunicationPattern` values and Section 8.2 defines a per-transport capability matrix. Build-time validation works. All patterns are realized in the wire format and transport templates for both SOME/IP and Zenoh.

| Pattern | Build-time validation | SOME/IP realization | Zenoh realization |
|---|---|---|---|
| `service.fire_forget` | OK | `app.send(request)` — method, no response | `session.put(key, envelope)` |
| `service.request` / `service.response` | OK | `app.send(request)` + `register_message_handler` + correlation table | `session.get` with on_reply closure |
| `event.subscribe` / `event.notification` | OK | `app.request_event` + `app.subscribe` / `app.unsubscribe` + refcount | `declare_subscriber` + RAII handle map |
| `field.get` / `field.set` | OK | `app.send(request)` to getter/setter method + response handler | `session.get` (read) / `session.put` (write) |

Compile-verified: `mesh_someip_multipattern_compile_verification` (Session C) and `mesh_zenoh_multipattern_compile_verification` / `mesh_zenoh_multipattern_runtime` (Session D) exercise all branches against real transport headers.

#### Architecture additions in Phase 3

- **Communication Pattern Semantics** (Section 8.1): Transport-agnostic event vocabulary (`service.request`, `event.subscribe`, `field.get`, etc.) enabling deploy.yaml-only middleware switching
- **Transport Capability Matrix** (Section 8.2): Build-time validation that SCXML communication patterns are supported by the bound transport
- **Pattern capability build check** (Section 7.7): sce-build emits build error when SCXML uses a pattern unsupported by its deploy.yaml transport

#### Transport templates

All transports share the unified `mesh_transport.h.jinja2` template via `{% elif %}` dispatch (Section 3.2):

- `someip` transport: SOME/IP via real vsomeip 3.7.x — service/instance/method IDs from deploy.yaml, TCP/UDP protocol selection, build-time pattern capability validation — **COMPLETE** (Session C: all 4 capabilities — FireForget via `app.send(request)`, RPC via method + `register_message_handler` + CBOR correlation table, PubSub via `app.request_event`/`app.subscribe`/`app.unsubscribe` + refcount, FieldAccess via getter/setter methods + response handlers)
- `zenoh_keyexpr` transport: Zenoh pub/sub via zenoh-cpp — device-shared session with `Config::insert_json5`, key expressions from deploy.yaml `extra` — **COMPLETE** (Session D: client-side realization of all four capabilities — `session.put` (FireForget/FieldWrite), `session.get` with on_reply closure (RpcRequest/FieldRead), `declare_subscriber` + RAII handle map (EventSubscribe/EventUnsubscribe). Server-side `declare_queryable` emission deferred to Session E alongside `<invoke type="sce:mesh-rpc">` lifecycle.)
- Additional transports as demand arises — each adds a `{% elif %}` block in the template following the established pattern (Section 6.4)

#### Infrastructure

- **deploy.yaml native QoS**: each transport section carries full transport-native QoS configuration, passed directly to template without abstraction
- **Remote `<invoke>` codegen**: invoke request/response/cancel as generated send/receive pairs over configured transport — *blocked on Phase 3.5*
- **SCE Forge procedure integration**: Forge `procedure` kinds work with Mesh remote `<invoke>` across device boundaries — *blocked on Phase 3.5*
- **Build-time verification**: interface match, cross-transport ordering warnings, pattern capability check

#### Entry sequence

1. Communication Pattern event semantics definition (Section 8.1 formalization) — COMPLETE
2. First transport template: `someip_transport` via real vsomeip 3.7.x — COMPLETE (all 4 capabilities: FireForget, RPC, PubSub, FieldAccess — Session C)
3. Second transport template: `zenoh_transport` via zenoh-cpp — validates that Communication Pattern Semantics abstraction is correct across middlewares — COMPLETE (all four categories: FireForget, RPC via queryable/get, PubSub via subscriber/put, FieldAccess — Session D)
4. Mesh-native event serialization (byte-stream group):
   a. Canonical CBOR `MeshEnvelope` wire format via `encodeEnvelope`/`decodeEnvelope` — COMPLETE (FireForget realized, others stubbed)
   b. SHM control-ring + payload-arena layout (Section 7.5) — replaces fixed-size `ShmEvent` — COMPLETE
   c. Receive path: transport drain → `raiseExternal` (no `step()` in drain) — scheduler-owned macrostep — COMPLETE for shm; COMPLETE for someip (Session C: `register_message_handler` + `receive_callback_` + correlation); COMPLETE for zenoh (Session D: `declare_subscriber` + `session.get` on_reply closures drive `receive_callback_` natively)
   d. End-to-end payload test: SCXML `<param>` → `_event.data` on receiver with type preservation — COMPLETE (commit `3a3e36df`)
5. Application-level test demonstrating deploy.yaml-only middleware switch — COMPLETE for FireForget (`mesh_middleware_switch_demo.sh`)

### Phase 3.5: Pattern Realization (next priority)

Realize the remaining 8 communication patterns at the wire and runtime level. Closes the gap between `pattern.rs` capability advertisements and what transports actually implement.

#### Design decisions (Session A, sign-off 2026-04-13; revised Session E1 path B/C, 2026-04-14)

| Axis | Decision | Rationale |
|---|---|---|
| Pattern enum | 9 base variants + immutable `wire_value: u16` + values 10-13 the patterns of a subscription to a published value (ADR 0152, D4) + values 14-20 assigned to full remote invoke lifecycle (§9.6.2) + value 21 `ParallelRegionDone` for distributed parallel-final barrier (§16.5) + value 24 `SendRefused` for an envelope the receiver of a store binding refused (§10.11). Discriminator overloading (e.g., reusing a wire value with a subject suffix) is **forbidden** — every semantic pattern has its own wire value. | Protobuf field-number convention; prevents wire breakage on future additions. Explicit wire values keep envelope dispatch a pure pattern-switch. |
| Wire encoding | **2-layer**: envelope = CBOR (RFC 8949), payload = per-event codec (`json` / `cbor` / `typed` / `raw`) | CloudEvents v1.0 precedent; default safe & debuggable, opt-in zero-overhead path for game/MMORPG workloads |
| Envelope field naming | Aligned with CloudEvents v1.0 (`id`, `source`, `type`, `subject`, `datacontenttype`, `data`) | Familiar to external integrators; future CloudEvents binding compatibility |
| Correlation ID | UUID v7 (RFC 9562, 16 bytes); v4 fallback acceptable when language lib lacks v7 | Distributed uniqueness for dynamic peers (zenoh peer mode, MMORPG clients, federated meshes) + monotonic ms-prefix for log ordering |
| **SCXML purity (Session E1 revision)** | **SCXML remains 100% W3C-standard except the single type value `<invoke type="sce:mesh-rpc">`.** All distribution-specific concerns (pattern classification, reply correlation, subscription scope, QoS) are either *inferred from topology at build time* or *declared in deploy.yaml*. The same SCXML runs in single-process, vehicle, IntraECU, and MMORPG deployments without modification. | "Same SCXML, three domains" is a core principle (§1). `sce:pattern`, `sce:reply-event`, `sce:reply-timeout`, `sce:qos` shipped in Sessions C-D are **deprecated in Session E1** — they leaked deployment concerns into state specification. |
| RPC model | **`<invoke type="sce:mesh-rpc">` is the sole RPC API.** W3C §6.4 provides the full lifecycle (`done.invoke.ID`, `error.invoke.ID`, `<cancel>`); `invoke_id` is the correlation token. The `<send sce:reply-event=...>` shortcut from Session C is deprecated — equivalent topology is now inferred from request/response event-name pairing. Blocking RPC rejected (RTC violation). | One blessed path eliminates dual documentation and migration ambiguity. |
| Pattern classification | **Inferred at build time** from event-name convention (`service.request.*` / `service.response.*` / `event.notification.*` / `field.get.*` etc.) + optional deploy.yaml `patterns:` override map. No SCXML-level pattern annotation. | Codegen already analyzes topology (who sends, who receives, who handles). Pattern follows from structure; annotating is redundant. |
| Request/response pairing | **Inferred at build time** from structural analysis: machine M handles `service.request.X` and raises `service.response.X` → M is the RPC server for X; runtime captures inbound envelope and auto-attaches `correlation_id`/`reply_to` to paired outbound. | Mirrors single-process SCXML where "reply" doesn't exist as a concept — just events. |
| Transport-native IDs | **deploy.yaml references external infrastructure config files** (`someip_config: ./vsomeip.json`, `zenoh_config: ./zenoh.json5`). sce-build parses the external file at build time to resolve service/method/event names → IDs. Inline `service_id`/`method_id` in deploy.yaml are deprecated. | `vsomeip.json` in automotive is auto-generated from ARXML/Franca IDL by OEM tooling — deploy.yaml duplicating IDs creates a sync burden. Single source of truth wins. |
| Subscription lifecycle | Dual-path, **both topology-inferred**: (a) `<onentry><send event="event.subscribe.X"/></onentry>` — codegen auto-emits `EventUnsubscribe` at the matching `<onexit>` (no author boilerplate); (b) deploy.yaml `subscriptions:` list for always-on machine-lifetime bindings | Author writes standard SCXML; lifecycle symmetry comes from codegen. |

#### MeshEnvelope schema (final)

CloudEvents-aligned field names. Wire form is canonical CBOR (RFC 8949 §4.2.1) with integer keys for size; alternate JSON form available for diagnostics.

```cpp
namespace SCE::Mesh {

/// Wire-stable pattern discriminator. Values are immutable once shipped.
/// Range 1-9 base patterns; 10-13 a subscription to a published value
/// (ADR 0152, D4; §8.1); 14-20 full remote invoke lifecycle
/// (§9.6.2); 21 distributed parallel-final barrier (§16.5).
/// Adding a variant requires a new wire value, never reuse.
enum class PatternKind : uint16_t {
    FireForget         = 1,
    RpcRequest         = 2,
    RpcReply           = 3,   // success or error — see envelope.rpc_status
    EventSubscribe     = 4,
    EventUnsubscribe   = 5,
    EventNotify        = 6,
    FieldRead          = 7,
    FieldWrite         = 8,
    FieldNotify        = 9,
    // 10-13 RESERVED for Stream* (wire-layer snapshot+delta optimization, §8.1) — DO NOT REASSIGN
    // 14-20 carry the full remote invoke lifecycle (§9.6.2). The wire
    //       values are pinned; DO NOT REASSIGN any of 14-20 for any
    //       other purpose.
    InvokeStart        = 14,
    InvokeStarted      = 15,
    ChildEvent         = 16,
    ParentEvent        = 17,
    InvokeDone         = 18,
    InvokeCancel       = 19,
    InvokeError        = 20,
    // 21 Distributed parallel-final barrier (§16.5, Session E2).
    ParallelRegionDone = 21,
    // 22 The durable receipt's acknowledgement (§10.11). In sce:std/mesh and
    //    the host cores; the C++ router, which carries no durable receipt,
    //    leaves it out of its PatternKind.h.
    DurableReceipt     = 22,
    // 23 The causal route's vector exchange and mark (§10.12).
    CausalVector       = 23,
    // 24 A store binding's: the session an envelope was sent to refused it
    //    (§10.11, "On a store binding"). In sce:std/mesh and the Rust host
    //    core; the C++ router, which carries no store binding, leaves it out.
    SendRefused        = 24,
};

/// Payload codec discriminator. Wire-stable; do not reuse values.
enum class PayloadCodec : uint8_t {
    None    = 0,   // payload absent (FireForget control messages)
    Json    = 1,   // default; W3C SCXML 5.10 _event.data
    Cbor    = 2,   // structured, smaller than JSON
    Typed   = 3,   // codegen-emitted binary using event schema
    Raw     = 4,   // user-supplied encoder (escape hatch)
};

/// gRPC-style status for RpcReply. Success = Ok, all others are errors.
enum class RpcStatus : uint8_t {
    Ok                 = 0,
    Cancelled          = 1,
    InvalidArgument    = 3,
    NotFound           = 5,
    Unavailable        = 14,
    Unimplemented      = 12,
    DeadlineExceeded   = 4,
    InternalError      = 13,
};

/// Cross-transport message envelope. CloudEvents v1.0 field naming where
/// applicable. Optional fields are CBOR-omitted when absent for size.
struct MeshEnvelope {
    // ── Required (CloudEvents core) ──
    std::array<uint8_t, 16> id;       // CE 'id' — UUID v7 (v4 fallback)
    std::string source;               // CE 'source' — sender machine name
    std::string type;                 // CE 'type' — SCXML event name
    PatternKind pattern;              // SCE extension; pattern discriminator
    PayloadCodec datacontenttype;     // CE 'datacontenttype' — payload codec
    std::vector<uint8_t> data;        // CE 'data' — payload bytes (codec-encoded)

    // ── Optional ──
    std::optional<std::string> subject;             // CE 'subject' — interaction key (someip method_id, zenoh key)
    std::optional<std::array<uint8_t, 16>> correlation_id;  // RPC req↔resp matching (UUID v7); the envelope a SendRefused refuses
    std::optional<std::string> reply_to;            // CE-extension; response routing endpoint
    std::optional<std::array<uint8_t, 16>> invoke_id;  // RESERVED for <invoke type="sce:mesh-rpc"> lifecycle
    std::optional<RpcStatus> rpc_status;            // RpcReply, absent = Ok; SendRefused, the class of the refusal
    std::optional<std::string> rpc_error_message;   // RpcReply non-Ok detail; SendRefused, why
    std::optional<uint64_t> deadline_unix_ms;       // RPC timeout absolute
    QosHints qos;                                   // delivery hints (best_effort, reliable, ordered)
};

}  // namespace SCE::Mesh
```

CBOR map integer keys (wire-stable):

| Key | Field | Required | Notes |
|---|---|---|---|
| 0 | id | yes | 16 bytes |
| 1 | source | yes | string |
| 2 | type | yes | string |
| 3 | pattern | yes | uint16 |
| 4 | datacontenttype | yes | uint8 |
| 5 | data | yes | bstr (may be empty) |
| 6 | subject | no | string |
| 7 | correlation_id | no | 16 bytes |
| 8 | reply_to | no | string |
| 9 | invoke_id | no | 16 bytes — reserved for `<invoke>` RPC |
| 10 | rpc_status | no | uint8 |
| 11 | rpc_error_message | no | string |
| 12 | deadline_unix_ms | no | uint64 |
| 13 | qos | no | nested map |
| 14 | sequence_no | no | uint64 — per-(source, target) monotonic; §10.6.3 |
| 15 | routing_id | no | 16 bytes — per-session routing UUID v7; §10.9 |
| 16 | parallel_id | no | string — §16.5 wire-21 region routing; set together with key 17 |
| 17 | region_id | no | string — §16.5 wire-21 region routing; set together with key 16 |
| 18 | child_session_id | no | string — §9.6.2 wire-15/16/18 child session id `<parent machine>:<invoke id>`, an XML Nmtoken |
| 19 | causal_epoch | no | uint64 — the view's epoch on a causal route; §10.12 |
| 20 | causal_vector | no | array of at most 64 maps `{hi, lo, seq}` — the sender's own entry first, then its delivered vector; §10.12 |
| 21 | instance | no | string of 1 to 64 characters of `A-Z a-z 0-9 . _ -` — which instance of an open machine sends (`instances: open`, docs/adr/0113, D1); absent when the sending machine is not open |
| 22 | causal_partner | no | 16 bytes — the replica a `causalVector` names as its repair partner, the one member that answers it; §10.12 |
| 23 | quoted_subject | no | string of at most 256 bytes — whom the sender quotes, by the name their issuer gives them, or, with no key 24, the name of a kind of one principal; ADR 0194, A1 |
| 24 | quoted_issuer | no | string of at most 1024 bytes — the issuer that vouches for the one key 23 names; never without key 23 |

Unknown integer keys MUST be skipped by readers. New fields use unused integers; never reuse.

Pattern value 22 is assigned to `DurableReceipt`, the acknowledgement of §10.11's durable receipt (receiver to sender, `sequence_no` the acknowledged mark, no other key). It is `durableReceipt` in `sce:std/mesh/pattern_kind`, and only a core that carries durable receipt sends it (the Rust host core); the C++ `PatternKind.h` leaves it out, since its build refuses a durable binding. On a durable binding key 14 is stamped on every envelope, not only on an ordered route. No key is added for either.

Pattern value 23 is `CausalVector`, the one control message of a causal route (§10.12): keys 19 and 20 carry its sender's epoch and delivered vector, `type` is the empty text, `datacontenttype` `None` and `data` empty. It never reaches an engine; a core that carries no causal route drops it. Key 22 carries the replica it names as its repair partner, when it names one, and is on no other envelope (ADR 0085, section 3.4).

Pattern value 24 is `SendRefused` (added by ADR 0116, "Amendment of 2026-12-25"): on a store binding, the session an envelope was sent to tells the session that sent it that it refused it (§10.11, "On a store binding"). Key 7 (`correlation_id`) is the refused envelope's id, key 6 (`subject`) its send id when it carried one, key 2 (`type`) its event, key 10 (`rpc_status`) the class of the refusal and key 11 (`rpc_error_message`) why; `datacontenttype` is `None` and `data` empty. The receiving session raises row 21 of §16.7 for it and never the event it names. A core drops one that arrives on any other binding, of which it is no message.

Key 21 is the second axis of a sender's identity on a binding to an open machine (docs/adr/0113, D1): `source` stays the machine's name and `instance` is the one of its copies that sends. `sce:std/mesh/envelope` declares it and every generated codec holds it to its bound. The Rust host core writes and reads it on both sides of the binding; the C++ `MeshEnvelope` holds it as `instance`, which the generated C++ router of an instance writes on every envelope it sends (amended by ADR 0181, decisions D1 and D8). Every other core writes none and skips one it reads, and its build refuses a deployment that declares an open machine (`mesh/codegen-open-instances-unsupported`).

Keys 23 and 24 are a **quote** (added by ADR 0194, the amendment of 2026-12-27, A1; ADR 0116, decision D4): a machine that judged a caller's credential itself, a gate, asks for a principal its receiver never met. The quote stands beside `source` and `instance` and replaces neither: the request is the gate's, for the one it quotes. It is a part of the envelope, so under the `key` authenticator the signature of the sending instance covers it (§22.9). A receiver takes one only for what its deployment lets the sending machine quote for, and refuses any other envelope that carries either key. `sce:std/mesh/envelope` declares both, and every generated codec and the C++ `MeshEnvelope` hold them; the Rust host core is the one that writes and reads them.

**The link frame.** On a link of version `framed` of the WebSocket and HTTPS bindings (§18.2, §22.2) an envelope travels inside a link frame, `sce:std/mesh/link_frame`, a CBOR map of its own that every host core generates from the one document, as it generates the envelope. Its keys are wire-stable as the envelope's are:

| Key | Field | Required | Notes |
|---|---|---|---|
| 0 | version | yes | uint8, `sce:std/mesh/link_version`: `framed` (2), the version of the binding the frame is written in; a reader refuses a frame of a version it does not read, and the closed set refuses one no variant declares |
| 1 | envelope | yes | bytes, at most 2^25 — the envelope's CBOR bytes as its author wrote them, which a relay forwards as they came |
| 2 | member | no | string — the machine name of the one member of a group the node at the other end forwards the envelope to alone; absent, every other member |

Key 0 is a number, where the envelope's key 0 is a byte string, so a frame is never read as an envelope nor an envelope as a frame. The frame adds nothing to the envelope and changes none of its keys: version `bare` (`1`) of either binding carries the envelope as it is, and a server serves both versions, telling them apart by the path (§18.1, §22.1). Added by ADR 0085, section 3.4, so that the answer to a causal vector reaches the one member whose vector asked over a binding whose group is a relay.

**Low-overhead path (game/MMORPG)**: a deploy.yaml binding may declare `codec: typed` + `correlation: none` + omit `subject`/`reply_to`. The resulting envelope serializes to ~12-18 bytes (id + source + type + pattern + codec + data length + payload), comparable to bespoke binary protocols while remaining within CBOR.

#### Pattern dispatcher

`TransportRouter` gains `wireReceiver(engine)` symmetric to existing `wireTo`/`wireSender`. Incoming envelopes dispatch on `pattern`:

```cpp
template<typename Engine>
class TransportRouter {
    void wireSender(Engine&);
    void wireReceiver(Engine&);

    void onIncoming(MeshEnvelope env, Engine& engine) {
        switch (env.pattern) {
            case PatternKind::FireForget:       handleFireForget(env, engine); break;
            case PatternKind::RpcRequest:       handleRpcRequest(env, engine); break;
            case PatternKind::RpcReply:         handleRpcReply(env, engine); break;
            case PatternKind::EventSubscribe:   handleSubscribe(env, engine); break;
            case PatternKind::EventUnsubscribe: handleUnsubscribe(env, engine); break;
            case PatternKind::EventNotify:      handleNotify(env, engine); break;
            case PatternKind::FieldRead:        handleFieldRead(env, engine); break;
            case PatternKind::FieldWrite:       handleFieldWrite(env, engine); break;
            case PatternKind::FieldNotify:      handleFieldNotify(env, engine); break;
        }
    }

    // RPC correlation table — keyed by invoke_id (<invoke type="sce:mesh-rpc">)
    // or correlation_id (topology-inferred response path).
    struct PendingRpc {
        std::string paired_response_event;          // SCXML event name to deliver on reply
        std::optional<std::array<uint8_t,16>> invoke_id;  // present for <invoke> path
        std::chrono::steady_clock::time_point deadline;
    };
    std::unordered_map<UuidKey, PendingRpc> pending_;

    // Subscription registry — keyed by (source, type)
    struct Subscription {
        SubscriptionScope scope;  // StateEntry | MachineLifetime
        std::string owning_state; // for StateEntry scope
    };
    std::unordered_map<SubscriptionKey, Subscription> subs_;
};
```

Per-transport native API mapping (codegen target):

| Pattern | SOME/IP (vsomeip) | Zenoh |
|---|---|---|
| RpcRequest (sender) | `create_request` + `send` | `session.get(key, query)` |
| RpcRequest (receiver) | `register_message_handler(REQUEST)` | `declare_queryable(key)` |
| RpcReply | `vsomeip::message::create_response` + `send` | `Query::reply(sample)` |
| EventNotify (publisher) | `offer_event` + `notify` | `declare_publisher` + `put` |
| EventSubscribe | `request_event` + `subscribe_eventgroup` | `declare_subscriber(key, callback)` |
| EventUnsubscribe | `unsubscribe_eventgroup` | drop subscriber handle |
| FieldRead | field getter via `register_message_handler` | `session.get(key)` |
| FieldWrite | field setter | `session.put(key, value)` |
| FieldNotify | field notifier (`notify` to subscribers) | `declare_publisher` on field key |

#### SCXML authoring model (path B: purity)

SCXML documents in SCE Mesh are **standard W3C SCXML 1.0** with exactly one extension point: the invoke type value `sce:mesh-rpc`. No `sce:*` attributes. No new elements. The document is portable to any conforming SCXML 1.0 processor (where it degrades gracefully — see compatibility analysis).

**RPC request (`<invoke type="sce:mesh-rpc">`)**

```xml
<state id="braking">
  <invoke type="sce:mesh-rpc" src="#brake_service" id="compute_force_inv">
    <param name="_mesh_event"       expr="'service.request.compute_force'"/>
    <param name="_mesh_deadline_ms" expr="100"/>
    <param name="velocity"          expr="v"/>
  </invoke>
  <transition event="done.invoke.compute_force_inv"  target="apply_brake"/>
  <transition event="error.invoke.compute_force_inv" target="brake_failed"/>
  <onexit>
    <cancel sendid="compute_force_inv"/>
  </onexit>
</state>
```

- **W3C §6.4.1 compliant**: `done.invoke.ID` / `error.invoke.ID` / `<cancel>` are all standard.
- Result delivered via `_event.data` per spec.
- `invoke_id` field in the envelope (CBOR key 9) carries a per-invocation UUID v7 the requester mints for correlation across the wire; the SCXML invoke id stays local (§9.5 wire mapping).
- `<cancel>` is a benign drop: local only, nothing is sent to the remote peer (§9.5).
- Reserved `<param>` names (stripped from payload, used as codegen metadata): `_mesh_event` (required, the SCXML event name), `_mesh_deadline_ms` (optional, request timeout). All other `<param>`s form the request payload. Shadowing a reserved name with a business payload is a build-time hard error (see §9.5 "Reserved-name conflict").

**RPC response (plain SCXML, no annotations)**

The server-side machine is standard SCXML:

```xml
<state id="serving">
  <transition event="service.request.compute_force" target="computing">
    <assign location="v" expr="_event.data.velocity"/>
  </transition>
</state>
<state id="computing">
  <onentry>
    <raise event="service.response.compute_force">
      <param name="force" expr="v * mass"/>
    </raise>
  </onentry>
</state>
```

Build-time inference (in `sce-build` topology analyzer):
1. Machine B has a `<transition>` on `service.request.X` → B is a candidate RPC server for X.
2. Within B's reachable control flow from that transition, B `<raise>`s `service.response.X` → confirmed server; `(request X, response X)` is a paired tuple.
3. Codegen emits the transport-native server primitive (`declare_queryable` for Zenoh, `register_message_handler` for SOME/IP).
4. Runtime captures the inbound envelope on receive (`correlation_id`, `reply_to` stashed in a per-transition slot). When the paired response `<raise>` fires, the transport layer auto-attaches the captured correlation and routes back via `reply_to`.

The inference is **static** — no SCXML annotation, no `#_reply` virtual target, no `sce:reply-to`. If the name convention is insufficient (e.g., response event name differs), deploy.yaml supplies an explicit pairing override (see `patterns:` in §14).

**Subscription lifecycle — state-entry path (plain SCXML)**

```xml
<state id="monitoring_brake">
  <onentry><send target="#bus" event="event.subscribe.brake_status"/></onentry>
  <transition event="event.notification.brake_status" target="..."/>
</state>
```

No explicit `<onexit>` unsubscribe is required in the simple case.

**Auto-symmetry eligibility rules** (build-time analyzer):

An `<onentry>` `<send event="event.subscribe.X">` qualifies for automatic `<onexit>` unsubscribe generation **iff all** of the following hold:

1. **Unconditional direct child**: the `<send>` is a direct child of `<onentry>` — not nested inside `<if>`, `<foreach>`, or any other conditional/iterative executable content.
2. **Non-iterative**: the `<onentry>` is not the body of a parallel-region fork that the same state can re-enter concurrently. (History re-entry is not a problem — see §3 below.)
3. **No manual unsubscribe present**: the state's `<onexit>` does not already contain, at any depth, a `<send event="event.unsubscribe.X">` for the same X. An explicit manual unsubscribe takes precedence and suppresses auto-generation.

If any condition fails, auto-generation is suppressed and the analyzer emits a **lint notice** directing the author to write an explicit `<onexit>` unsubscribe. The notice is not a build error — the document still compiles — but subscription lifecycle becomes the author's responsibility.

**Edge case semantics** (runtime, regardless of auto-generation):

- **Conditional subscribe**: `<if cond><send event="event.subscribe.X"/></if>` inside `<onentry>`. No auto-unsubscribe is generated. Author must match with an explicit conditional unsubscribe in `<onexit>`. The mesh runtime maintains a **per-(machine, event)** subscription refcount (§10.5 dedup layer is separate); an `unsubscribe` when refcount is zero is a silent no-op, not an error.
- **History re-entry**: when a state with an auto-symmetric subscribe is re-entered via `<history>`, standard W3C semantics re-run `<onentry>` on re-entry, which re-issues `event.subscribe.X`. The runtime refcount treats this as a **fresh subscription**; the prior exit had already issued `event.unsubscribe.X`, so refcount returns to 1.
- **Parallel region subscribe**: a subscribe inside one `<parallel>` region lives for that region's active lifetime. Auto-unsubscribe fires on region exit (which includes the enclosing parallel's exit). If two sibling regions both subscribe to the same X, each has an independent subscribe/unsubscribe pair; refcount reaches 2 while both are active and decrements to 0 when both exit.
- **Duplicate subscribe in the same `<onentry>`**: structurally redundant; the analyzer emits a warning. Runtime refcount still tracks each pair correctly.
- **Subscribe without matching unsubscribe**: if analysis determines that a subscribe's state may be exited via a transition path that skips the state's own `<onexit>` (impossible under W3C normal exit-set semantics, but trivially possible for cross-region transitions under permissive mode §16.4 after auto-merge), the analyzer emits a lint. Auto-generated unsubscribes always fire on normal exit-set computation; paths that skip `<onexit>` (there are none in standard SCXML) would leak subscriptions — but W3C guarantees this cannot happen, so the concern is theoretical.

Author opts into automatic symmetry by writing the subscribe in a qualifying position. Explicit manual unsubscribe is always accepted and takes precedence. Mixing is fine — an author may auto-symmetry one state and hand-write another in the same machine.

**Subscription lifecycle — machine-lifetime path (deploy.yaml only)**

```yaml
machines:
  ecu_brake:
    transport: someip
    subscriptions:
      - event: event.notification.vehicle_speed
        source: "#chassis"
```

Codegen emits subscribe on engine init, unsubscribe on engine shutdown. SCXML document is not touched.

**Choosing between the two paths**

| Concern | State-entry (plain SCXML) | Machine-lifetime (deploy.yaml) |
|---|---|---|
| Subscription scope | Per-state — auto-unsubscribe at exit | Per-router — subscribe at init, unsubscribe at shutdown |
| Events delivered during state re-entry cycle | **Dropped** during the exit → re-entry window (subscriber undeclared at exit, redeclared on next entry) | **Delivered** — subscription spans the router's entire lifetime. The build-time resolver synthesises an implicit target per `subscriptions.source`, so the subscribe envelope dispatched at `init()` reaches the transport through the same `route_send` path SCXML-driven sends use. |
| Author surface | Standard SCXML `<send event="event.subscribe.X"/>` in `<onentry>` | No SCXML change; deploy.yaml `machines.<name>.subscriptions:` |
| Bus cost | Subscription present only while the owning state is active | Subscription present for the router's entire lifetime |
| Use when | Interest is genuinely scoped to a state — e.g. monitoring state subscribes to a diagnostic event, closing it on exit frees peer fan-out | Event delivery must not drop across state changes — e.g. vehicle-speed telemetry feeding multiple states concurrently |

The state-entry path's re-entry window is intrinsic to its semantics: the synthetic `event.unsubscribe.X` on exit is a real transport-level undeclare, and the re-entry's `event.subscribe.X` is a real redeclare. Between the two, no subscriber is active on the transport. This is transport-behaviour-as-declared, not a transport defect — authors who need at-least-once delivery across state transitions should pick the machine-lifetime path.

Mixing is supported by design: one machine may declare both a machine-lifetime subscription (continuous telemetry) and a state-entry subscribe (scoped interest) for different events on the same binding. Both paths compose through the same subscription refcount (SCE_MESH.md §13 refcount) — a duplicate subscribe on the same `(target, event)` is a refcount no-op, and the state-entry unsubscribe refs down only its own contribution.

#### External infrastructure config integration

Industrial deployments already carry native transport configuration, often auto-generated from OEM tooling:

- **SOME/IP**: `vsomeip.json` — service/instance/event-group/method IDs, routing manager, security policies. Typically generated from ARXML (AUTOSAR XML) or Franca IDL.
- **Zenoh**: `zenoh.json5` — session mode, endpoints, scouting config, ACL.
- **DDS**: Cyclone DDS XML — discovery peers and tags, transport selection, buffer sizes, thread scheduling, tracing.

SCE Mesh **does not duplicate** these. deploy.yaml references the external file by path and resolves names → IDs at build time:

```yaml
topology:
  brake_ecu:
    transports:
      someip:
        config: ./config/vsomeip.json        # external file, single source of truth
        application_name: brake_app          # matches vsomeip.json applications[*].name
      zenoh_keyexpr:
        config: ./config/zenoh.json5         # external file
      dds:
        domain_id: 71                        # isolation unit; wins over the file
        config: ./config/cyclonedds.xml      # external file, or inline XML
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control           # resolved against vsomeip.json → service_id
            events:
              service.request.compute_force:
                method: compute_force         # resolved → method_id
              event.notification.status:
                event_group: status_group     # resolved → event_group_id + event_id
```

Build-time resolution:
1. `sce-build` parses `vsomeip.json` at generation time using a **minimal partial-schema serde model** — only the fields SCE Mesh consumes are declared (see table below); all other fields are tolerated (no `deny_unknown_fields`) because vsomeip.json is owned by the platform team / OEM tooling, not by SCE.
2. For each named entity in deploy.yaml (`service: motor_control`), it looks up the matching entry and embeds the numeric ID in generated code.
3. Unresolved names → hard build failure (never silent). This replaces the runtime misconfigurations that Session C/D's inline `service_id: 0x1234` style would only catch at bus contact.

**DDS is a passthrough, not a resolution.** SOME/IP and Zenoh configs are *read* by sce-build, because deploy.yaml names entities (`service: motor_control`) that only the external file can turn into IDs. A DDS binding names its topic directly, so there is nothing to resolve: `transports.dds.config:` is handed to the participant constructor verbatim — as a file name, or as the XML itself when the value starts with `<`. sce-build therefore does not parse it, and a malformed file surfaces at participant creation rather than at build time. The reason to declare it in deploy.yaml regardless of that is reproducibility: the alternative is the `CYCLONEDDS_URI` environment variable, which lives outside the file that describes the deployment and cannot differ between two processes started from one shell.

What it does **not** open is QoS. Cyclone's XML configures the DDSI stack, while the §8.2 leg QoS (RELIABLE/KEEP_ALL/VOLATILE for request-reply, KEEP_LAST(1)/TRANSIENT_LOCAL for notifications) is set through the DDS API at endpoint creation. The derivation stated in §8.2 is therefore unaffected by this field — a deployment can retune discovery and transport without being able to silently break the pattern semantics.

Minimum vsomeip.json fields consumed by sce-build:

| deploy.yaml reference | vsomeip.json path | Used for |
|---|---|---|
| `service: <name>` | `services[*]` where `services[*].name == <name>` (vsomeip-standard name field) | Resolves `service_id`, `instance_id` |
| `method: <name>` | `services[*].methods[*]` where matching `name` | Resolves `method_id` |
| `event_group: <name>` | `services[*].eventgroups[*]` where matching `name` | Resolves `event_group_id` and the contained event id |
| `getter: <name>` / `setter: <name>` | `services[*].methods[*]` (field accessors are methods in SOME/IP) | Resolves the getter/setter `method_id` |
| `application_name: <name>` under `topology.<device>.transports.someip` | `applications[*]` with matching `name` | Binds the generated runtime to a vsomeip application identity |

Unresolved names produce a single consolidated error per build:
```
error: deploy.yaml references SOME/IP entities that do not exist in
       ./config/brake_ecu/vsomeip.json:
         - service "motor_control"     → no services[*] with name == "motor_control"
         - method "apply_force"        → no methods[*] with name == "apply_force"
                                         in service "brake_control"
```

The minimum-schema approach keeps SCE's dependency on vsomeip surface small: any vsomeip configuration feature not listed here (routing manager trace filters, security policies, service-group mappings, etc.) passes through untouched to vsomeip at runtime. SCE never rewrites the file.

**Per-event `service:` — not supported.** A binding's `service:` reference is binding-level only; the per-event `events:` entries carry `method` / `event_group` / `getter` / `setter` but **no** `service:`. A target identity (`#motor`) resolves to exactly one SOME/IP `{service_id, instance_id}` pair, so "this event on the same target actually routes to a different service" would require a second logical target — declare it as a separate binding (`#motor_ctrl` vs. `#motor_diag`) and `<send>` to the appropriate target, rather than overloading per-event `service:`. sce-build rejects `service:` inside an `events:` entry as an unknown field.

Inline numeric IDs in deploy.yaml remain supported for incremental migration of existing Session C/D test fixtures but are **deprecated** and will be removed after migration in Session E1.

**Build-time consistency check (3-way)**

Every named event traverses three declaration points. They must agree:

1. **SCXML**: `<send event="service.request.compute_force"/>` / `<transition event="...">` — defines what the state machine expects.
2. **deploy.yaml**: `events.service.request.compute_force.method: compute_force` — maps the SCXML event name to an external entity name.
3. **vsomeip.json**: `services[X].methods[].name == "compute_force"` — defines the numeric ID.

sce-build enforces all three alignments and fails the build on any gap:
- SCXML event used in `<send>` with no deploy.yaml binding → build failure.
- deploy.yaml name `compute_force` absent from `vsomeip.json` → build failure.
- Request/response pair inferred by topology analyzer but one side missing → build failure.

#### W3C SCXML 1.0 compatibility analysis

The only SCXML extension is the invoke `type` value `sce:mesh-rpc` (W3C §6.4 allows implementation-defined type URIs). No extension attributes, no extension elements.

| Extension point | Standard? | Behavior in conforming SCXML 1.0 processor |
|---|---|---|
| `<invoke type="sce:mesh-rpc">` | W3C §6.4 — type is implementation-defined URI | Unknown type → `error.execution` raised per §6.4.1. Document author can catch via standard `<transition event="error.execution">`. Document itself remains parseable. |
| `<send target="#machine_id">` | W3C §6.2.4 — IO processor target URIs are implementation-defined | Unknown target → `error.execution`. Behavior is domain-standard. |
| Event names with dot-delimited conventions (`service.request.*`, `event.notification.*`, `field.get.*`) | W3C §5.10 — event names are arbitrary dot-delimited tokens | Plain event names. Conventions are for SCE tooling only; the processor sees ordinary strings. |
| Target `#_reply`, `#_bus`, etc. | *Not used — rejected in Session E1* | — |
| `sce:*` attributes | *Not used — removed in Session E1* | — |

**Conclusion**: A foreign SCXML 1.0 processor parses the document cleanly (XML is valid; no foreign namespaces except `sce:mesh-rpc` as a type value), and executes every construct except `<invoke type="sce:mesh-rpc">`, which fails locally with `error.execution` — a fault the author already handles for any unsupported invoke type per §6.4.1.

Degradation is natural and does not require porting work. A user-facing compatibility guide (`docs/MESH_SCXML_COMPATIBILITY.md`, delivered in Session E1) walks through this with examples.

#### Session C/D attribute deprecation (Session E1 cleanup)

Sessions C and D shipped these `sce:*` attributes on `<send>`. They are **removed in Session E1**. The removal went through a staged deterministic migration so in-tree fixtures could be migrated one by one:

**Stage 1 (Session E1 start, transitional)**: parser accepted the attribute, emitted one warning per occurrence (with file + line), and ignored the attribute value. Build succeeded. This let Session C/D test fixtures continue to compile during migration.

**Stage 2 (Session E1 end, current state — `sce-build` HEAD)**: parser **rejects** the attribute as a hard error (`DiagnosticCode::ValidationRemovedAttribute`, `validation/removed-attribute`). Build fails with a diagnostic pointing to this deprecation table. Third-party documents carrying the attributes must migrate before building against Session E1 or later.

§5 QoS summary, §14 deploy.yaml schema, and this table all reference the same migration. The Stage 1 warning infrastructure has been removed from `sce-build`; only Stage 2 hard-error enforcement remains. Authors targeting Session E1 or later should read this table as authoritative.

| Shipped attribute | Removed in | Replacement |
|---|---|---|
| `sce:pattern="request"` | Session E1 | Topology analyzer infers pattern from event-name convention + optional deploy.yaml `patterns:` override. |
| `sce:reply-event="..."` | Session E1 | Topology analyzer pairs `service.request.X` ↔ `service.response.X` structurally. For cross-name pairing, deploy.yaml `patterns:` declares the mapping. Primary RPC path is `<invoke type="sce:mesh-rpc">`. |
| `sce:reply-timeout="500"` | Session E1 | `<invoke>` `<param name="_mesh_deadline_ms">` (textbook W3C path, see §9.5) or deploy.yaml per-binding deadline. |
| `sce:qos="reliable"` | Session E1 | deploy.yaml transport-native QoS (§5). |
| `sce:deadline`, `sce:priority` | Session E1 | deploy.yaml transport-native QoS. |

Session C/D test fixtures are migrated to the inferred/deploy.yaml-only form as part of Session E1.

#### Migration plan (existing FireForget E2E acid test)

Current FireForget tests that MUST continue to pass throughout Phase 3.5:

| Test | Current wire | Migration |
|---|---|---|
| `tests/mesh/test_mesh_local.cpp` | `MeshEnvelope` via `dispatchEnvelope` | DONE — `route_send` local uses shared dispatch helper |
| `tests/mesh/test_mesh_shm_runtime.cpp` | CBOR envelope over ShmChannel | DONE — `channel.send(env)` / `drain()` with internal encode/decode |
| `tests/mesh/test_mesh_shm_payload_runtime.cpp` | CBOR envelope + JSON payload | DONE — `datacontenttype=Json`, `_event.data.force == 42` guard passes |
| `tests/mesh/test_mesh_someip_runtime.cpp` (compile-only) | CBOR envelope in vsomeip payload | DONE — `encodeEnvelope(env)` in generated send function |

Migration acid test for Session B completion:
1. All 4 tests above pass with envelope-on-wire (FireForget path through dispatcher).
2. Non-FireForget patterns return `RpcStatus::Unimplemented` envelopes (stub).
3. W3C 404 conformance suite shows zero regressions.

#### Entry sequence (multi-session)

Sessions B-E execute the design above. Each session is a working unit; estimates are not commitments.

| Session | Scope | Acid test |
|---|---|---|
| **A (this)** | Design + sign-off (this section) | User approval of all 5 axes + envelope schema |
| **B (DONE)** | Replace `MeshSendRequest` with `MeshEnvelope`; CBOR codec (`MeshEnvelopeCodec`); shared dispatch helper (`MeshDispatch.h`); ShmChannel symmetric send/drain; UUID v7 (`sce::uuid`); `MeshSendRequest.h`/`MeshWireFormat.h` deleted | All 4 FireForget E2E tests pass on envelope wire; W3C zero regression; `grep -r MeshSendRequest` → 0 code matches |
| **C (DONE)** | SOME/IP multi-pattern: pattern-branching send (`send_to_X` switches on `PatternKind`), RPC correlation table (`pending_rpcs_` with mutex), `register_message_handler` for RPC response + event notify + field notify, `sce:reply-event` SCXML attribute parsed + threaded to codegen, `resolvePattern()` build-time event→PatternKind lookup in `wireTo()`, `MeshDispatch.h` handles RpcReply/EventNotify/FieldNotify inbound patterns, deploy.yaml extended with `event_group_id`/`event_id`/`getter_id`/`setter_id`. 32/32 tests GREEN. | Existing `mesh_someip_compile_test` + all 32 ctest pass |
| **D (DONE)** | Zenoh multi-pattern client-side realization: `send_zenoh` TransportRouter member dispatches on `PatternKind` (put for FireForget/FieldWrite; `session.get` with on_reply closure for RpcRequest/FieldRead; `declare_subscriber` + `zenoh_subscribers_` RAII handle map for EventSubscribe/EventUnsubscribe). Native correlation replaces `pending_rpcs_` — zenoh runtime delivers replies to the capturing closure. `find_package(zenohc)` precedes `find_package(zenohcxx)` to resolve the `zenohcxx::zenohc` target. ZENOH capability descriptor adds `RequestReply`. Multi-pattern compile-only + peer-mode runtime E2E (TCP locator discovery, no daemon) validate all five switch branches. **Post-review textbook refactor**: `wireTo()` removed entirely; `TransportRouter<SenderEngine, LocalEngines...>` takes the sender in its ctor, stores a `SenderEngine& sender_` const reference, installs `setMeshSendCallback` in the ctor body. Replaces type-erased mutable `receive_callback_` with direct `dispatchToSender()` — race on reassignment is structurally impossible. All call sites migrated; no legacy stub. Pattern-capability negative test restored (shm+RPC replaces the deleted zenoh case). | Multi-pattern peer-mode E2E without daemon: `mesh_zenoh_multipattern_runtime` 1/1 PASS (FireForget, RpcRequest round-trip with `sce:reply-event` rewrite, EventSubscribe → EventNotify, FieldRead, EventUnsubscribe handle drop). 35/35 ctest + 369/369 cargo test GREEN. |
| **E1 (path C, in progress)** | **SCXML purity + mesh-rpc correction**. Architectural correction: remove `sce:pattern`/`sce:reply-event`/`sce:reply-timeout`/`sce:qos`/`sce:deadline`/`sce:priority`; migrate Session C/D test fixtures. External config integration: deploy.yaml references `vsomeip.json` / `zenoh.json5`; `sce-build` parses them at build time. 3-way consistency check. Topology-inferred request↔response pairing. `<invoke type="sce:mesh-rpc">` full lifecycle (§9.5). Subscription dual-lifecycle (state-entry auto-symmetry + deploy.yaml machine-lifetime). **W3C compat doc**: `docs/MESH_SCXML_COMPATIBILITY.md`. No partition/distribution machinery yet. | (1) All Session C/D tests migrated, zero `sce:*` attributes remaining on `<send>`; (2) `<invoke type="sce:mesh-rpc">` integration test passes on zenoh or someip; (3) 3-way consistency check rejects a seeded misnamed method at build time; (4) reserved-name conflict rule rejects a seeded `<param name="_mesh_event">` collision at build time; (5) `docs/MESH_SCXML_COMPATIBILITY.md` landed; (6) 35+ ctest + 369+ cargo test green, zero regressions. |
| **E2 (path C, next)** | **Distributed conformance foundation**. Transport Contract (§10.4); `custom_tcp` reference transport; mesh runtime dedup layer (§10.5); `_event` field wiring (§10.7) including structured `error.*` data (§10.7.1); sender-hold delayed send + cancel (§10.8); `partitions:` schema in deploy.yaml with explicit coverage rule (§14); distributability analyzer + auto-merge (§16.3/16.4); parallel `<final>` barrier runtime + `ParallelRegionDone` wire pattern 21 (§16.5); `error.communication` catalog (§16.7); IRP distributed harness (§16.8) for the `<parallel>`-only distributable subset. | (1) `custom_tcp` transport passes a minimal FireForget E2E; (2) dedup layer suppresses seeded duplicate envelopes; (3) sender-hold cancel test: cancel before emit_at leaves zero wire traffic; (4) Distributed IRP harness runs the `<parallel>`-only `distributable: yes` subset with identical verdicts to single-process; (5) Distributability analyzer correctly flags R1/R2 violations in seeded test documents; (6) `merged_single_partition` label appears for seeded shared-write test; (7) Parallel `<final>` barrier test: N region partitions each reach `<final>` → root raises `done.state.PAR` at correct macrostep boundary; (8) zero regressions of E1 acid tests. |
| **F (path C, after E2)** | **Full remote `<invoke type="scxml">` + complete IRP distributed coverage**. Wire patterns InvokeStart/InvokeStarted/ChildEvent/ParentEvent/InvokeDone/InvokeCancel/InvokeError (§9.6.2). `_event.invokeid`/`origin` wiring for child events (§9.6.3). `<finalize>` at parent's macrostep on child events (§9.6.4). `autoforward="true"` parent→child forwarding (§9.6.5). Inline `<content>` precompilation — synthesize `<parent>__sce_synth_invoke__<id>` machines (§9.6.6), with collision detection. Extend IRP distributed manifest to cover `<invoke type="scxml">`-using tests. Foreign processor compatibility harness (graceful `error.execution` validation with an external SCXML 1.0 reference interpreter). Mesh Conformance Suite: distributed-only tests exercising §10.4/10.5/10.8/16.5/16.7 edge cases not covered by W3C IRP. | (1) All IRP tests classified `distributable: yes` pass in both single-process and distributed mode; (2) Remote `<invoke>` lifecycle test across processes (done/error/cancel) (**LANDED** — done: `mesh_session_f_wire_roundtrip` / tests/mesh/test_mesh_session_f_wire_roundtrip.cpp drives the wire-14 `InvokeStart` → wire-15 `InvokeStarted` → wire-18 `InvokeDone` round-trip, parent observes `done.invoke.remote_inv`; error: `mesh_session_f_not_implemented_verification` / tests/mesh/test_mesh_session_f_not_implemented.cpp exercises the §9.6 L1393 local-raise path — `performScxmlInvokeStart` returns false absent a peer transport binding and the parent raises `error.execution` with `SESSION_F_TRANSPORT_UNAVAILABLE` without wire traffic, wire-20 envelope round-trip itself is scoped to a future cross-device Session F continuation per the same spec paragraph; cancel: `mesh_session_f_cancel` / tests/mesh/test_mesh_session_f_cancel.cpp drives `<transition target="cancelled">` whose `onexit` emits wire-19 `InvokeCancel`, worker `WorkerSessionHost::onWire19` invokes `adapter->cancel()` and erases the session, parent reaches `cancelled` without observing `error.execution`; cross-device custom_tcp (Session 3 Stage B, 2026-04-24): `mesh_session_f_crossdev_lifecycle` / tests/mesh/test_mesh_session_f_crossdev_lifecycle_parent.cpp + _worker.cpp drives the same wire-14 → wire-15 → wire-18 path across a two-process two-ecu boundary — worker announces its kernel-ephemeral `Server::local_endpoint()` via the `LISTEN_ENDPOINT=` orchestrator handshake, parent threads it into `TransportRouter::init(PortOverride)` (first router-level consumer of the Session 2b plumbing), reaching `State::Pass` via `done.invoke.*`; single-process someip (Session 4b, 2026-04-25): `mesh_someip_scxml_invoke_roundtrip` / tests/mesh/test_mesh_someip_scxml_invoke_roundtrip.cpp drives wire-14 → wire-15 → wire-18 over vsomeip's internal routing (SD disabled, parent's `<machine>_scxml_invoke_app_` as the nominated routing manager per vsomeip_scxml_invoke.json) — each TransportRouter instantiates a dedicated `<machine>_scxml_invoke_app_` distinct from any per-`<send>`-target application so the SCE-reserved 0x8100..0x81FF service range never shares an OEM vsomeip.json application (§13 boundary); someip service-ID allocation (Session 4c, 2026-04-25, superseded by RFC F.X-1): the FNV-1a collision validator was replaced by the hybrid counter + optional-pin allocator `assign_invoke_service_ids`, which is collision-free by construction; `validate_someip_scxml_invoke_service_ids` in sce-build/crates/emit/src/mesh/deploy.rs rejects the three shapes the allocator can still produce (`mesh/deploy-someip-scxml-invoke-service-id-overflow`, `-pin-out-of-range`, `-pin-collision`); single-process zenoh (Session 5, 2026-04-25): `mesh_zenoh_scxml_invoke_roundtrip` / tests/mesh/test_mesh_zenoh_scxml_invoke_roundtrip.cpp drives the same wire-14 → wire-15 → wire-18 path over Zenoh peer-mesh routing — both routers share the device-wide `zenoh_session_` (Zenoh has no §13 OEM boundary equivalent, so the SCE-reserved §9.6 namespace is carved out via the `sce/scxml_invoke/` key-expression prefix instead of session identity), each ScxmlInvokeEndpoint declares its Publisher with `Z_CONGESTION_CONTROL_BLOCK + Z_PRIORITY_DATA` so wire-14/18 cannot silently drop on a slow subscriber, and the test fixture's relay session (anchoring peer-mesh convergence at `tcp/127.0.0.1:17448` per `RESOURCE_LOCK zenoh_invoke_port_17448`) mirrors the `mesh_zenoh_runtime` motor↔brake handshake shape; two-host cross-device someip + zenoh (Session 5b, 2026-04-25): `mesh_someip_scxml_invoke_crossdev` and `mesh_zenoh_scxml_invoke_crossdev` (tests/mesh/test_mesh_{someip,zenoh}_scxml_invoke_crossdev_{parent,worker}.cpp) drive the same wire-14 → wire-15 → wire-18 round-trip across distinct Linux netns wired by veth — parent on 172.16.10.1, worker on 172.16.10.2, reaching the peer through SOME/IP-SD multicast (vsomeip_scxml_invoke_crossdev_{parent,worker}.json with `service-discovery.enable: true`) or Zenoh peer-mesh listen/connect (parent listens at tcp/172.16.10.1:17449, worker connects), gated on the `SCE_ENABLE_NETNS_TESTS` CMake option with `SKIP_RETURN_CODE 77`, which the orchestrator exits only where no user namespace can be made; donedata payload evidence: `mesh_session_f_crossdev_donedata` / tests/mesh/test_mesh_session_f_crossdev_donedata_parent.cpp + _worker.cpp scales this to the three `<donedata>` shapes (`<param>`, primitive `<content expr>`, nested object/array/integer) each with its own ephemeral port, parent seeds a three-entry `PortOverride::peer_connect_endpoints` map over the multi-peer `LISTEN_ENDPOINT_<peer>=` handshake, reaching Pass proves decoded `_event.data` equivalence to the shm baseline at the semantic level — byte-identical wire is structurally impossible across transports due to CBOR + length-prefix framing divergence; two-host SOME/IP + Zenoh donedata matrix (Session 5c, 2026-04-25): `mesh_someip_session_f_crossdev_donedata` and `mesh_zenoh_session_f_crossdev_donedata` (tests/mesh/test_mesh_{someip,zenoh}_session_f_crossdev_donedata_{parent,worker}.cpp) reuse the same three SCXMLs verbatim over SOME/IP-SD multicast and Zenoh peer-mesh respectively across two veth-paired network namespaces, sealing the transport-axis abstraction proof at three transports × three donedata shapes on live wire evidence — the SOME/IP worker process hosts THREE vsomeip applications (alphabetically-middle `worker_session_f_donedata_content_scxml_invoke` owns the routing manager, the other two run as RM-clients) so 5c is also the first SCE fixture exercising live multi-app RM-client multiplexing across netns and the first multi-machine deploy.yaml consumer of the Session 4c FNV-1a collision validator's reject path); (3) `autoforward="true"` forwarding test (**LANDED** — `mesh_session_f_autoforward` / tests/mesh/test_mesh_session_f_autoforward.cpp; parent `<invoke autoforward="true">` + test driver `raiseExternal(Event::Trigger)` → `forwardToAutoforwardChildren` routes through `performScxmlInvokeParentEvent` which publishes wire-17 `ParentEvent` on `/sce_p2c_<parent>_<worker>` → worker `WorkerSessionHost::onWire17` calls `adapter->raiseExternal("trigger", data, "")` → child `<transition event="trigger" target="done">` fires → host tick observes `isFinal()` and emits wire-18 `InvokeDone` → parent `done.invoke.remote_inv` → `State::Pass`, closing the full §9.6.5 autoforward round-trip); (4) Inline `<content>` synthesized child executes on a different partition (**LANDED** — `mesh_synth_invoke_override_e2e` / tests/mesh/test_mesh_synth_invoke_override_e2e.cpp; parent parses inline `<content>` → parser materialises `parent_synth_inline__sce_synth_invoke__remote_inv.scxml` → `deploy_synth_inline.yaml` places parent and synth in distinct partitions → wire-14 `InvokeStart` / wire-15 `InvokeStarted` / wire-18 `InvokeDone` round-trip fires `done.invoke.remote_inv`); (5) Synthesized-name collision test is rejected at build time (**LANDED** — `mesh_partition_rule5_rejection` / tests/mesh/partition_rule5_synth_infix_collision.yaml; author-declared machine id `motor_partition__sce_synth_invoke__ghost` with no matching parent stem fires `mesh/deploy-partition-synth-infix-collision` via `validate_synth_invoke_infix` — the §9.6.6 rule 3 explicit-override carve-out remains gated on a sibling parent entry); (6) Mesh Conformance Suite 100% pass; (7) Zero single-process regressions. |

#### Out of Phase 3.5 scope

- Additional transports (DDS, gRPC, MQTT, UDP) — Phase 4
- The serving of a subscription to a published value (ADR 0152; wire values 10-13, §8.1): the Rust host core alone carries it
- Performance optimizations (drain allocation, Lua compile bypass, double serialization) — re-evaluated after envelope settles
- Middleware-level service discovery (SCE-maintained peer tables, IDiscovery trait, `runtime_targets_` map) — rejected; transport-native routing is not reimplemented (§3.3 invariant)
- Cross-transport automatic bridging codegen — rejected; bridging is explicit SCXML responsibility (§14.5)
- Runtime target selection via binding placeholders — landed in §14.4 (Phase 5)
- True blocking RPC (`sce:blocking="true"`) — rejected; revisit only if a concrete use case forces it

### Phase 4: Game Scale (Directional — refined after Phase 3)

High-throughput batch processing for massive entity counts.

- `GameLoopScheduler` with SoA (Structure of Arrays) layout
- `udp_transport` + `grpc_transport` templates
- Batch event processing (group by event type)
- Zero-allocation event pool (arena allocator)
- ECS integration API
- Delta state synchronization (changed-state-only client updates)
- **Codegen trade-off**: SoA layout requires a second codegen mode alongside the existing per-instance AoS generation. Evaluated based on Phase 3 benchmarks

### Phase 5: Runtime Target Selection (landed)

Runtime selection of a remote target *instance* within an already-declared binding. Scope kept deliberately narrow; see §3.3 for the design invariant (SCE does not reimplement transport discovery).

**Foundation (landed)**:
- **Binding value-field placeholder grammar** (§14.4) — `{name}` tokens in Zenoh `key:` / DDS `topic:` and the `instance_from: <param-name>` binding field for SOME/IP are parsed, capability-gated on the `pool_shape` x `pool_member_carrier` axes, and substituted at runtime. Zenoh emits `zenoh::KeyExpr(std::string(...) + ...)` at the send site; DDS substitutes each `members:` entry at build time and builds that member's `Dds::Client` at init, then selects among the pre-built endpoints; SOME/IP emits a `request_service(SERVICE, i)` loop over `instances:` at init and validates runtime values against the list before `set_instance`. Placeholder substitution failures (SOME/IP instance out-of-set, missing placeholder name, malformed payload) are pre-envelope setup faults and raise `error.execution` with `reason=INVOKE_SRC_NOT_FOUND` per §10.7.1 — no wire envelope is emitted, so no `RpcStatus` applies (§9.5 three-tier error table).
- **Transport capability gating** — the `TransportDescriptor::pool_shape` and `::pool_member_carrier` registry axes; custom_tcp / shm / local / can carry `pool_shape: None` and a binding on them carrying a placeholder is rejected at parse time (`mesh/deploy-pool-not-supported-by-transport`).
- **`<invoke type="sce:mesh-rpc" srcexpr>`** (§9.5) — parser accepts `srcexpr` with the exactly-one rule against `src`, typed as the `MeshRpcTarget` sum type so "both empty" and "both set" are structurally impossible. `srcexpr` is evaluated at `<invoke>` entry through the datamodel; the resolved `#<name>` is looked up in static topology. A miss is a pre-envelope setup fault — `error.execution` with `reason=INVOKE_SRC_NOT_FOUND` per §10.7.1 (§9.5 three-tier error table). No retry, no wait.

**Rejected (explicitly, not deferred)**:
- Cross-target RPC reply — **landed** as the §14.6 `reply_from:` responder set (transport-gated on `supports_cross_target_reply`). It needed no peer table: the correlation tables were already keyed on a sender-minted identifier, so the work was to scope which peers may match one, not to build routing.
- Middleware-level service discovery (IDiscovery trait / `runtime_targets_` map / SCE-maintained peer tables) — transport-native routing is the source of truth (§3.3)
- Cross-transport automatic bridging codegen — bridging is explicit SCXML responsibility (§14.5)
- `discovery.mode: static | dynamic` deploy-level switch — runtime target selection is a per-binding property, not a deployment mode
- `PEER_NAME_COLLISION` error.communication row — SCE does not maintain a peer table, so collisions are not observable at the SCE layer
- Server-side pool (`server.instances: [...]`) — moved into Phase 6 landings; see §14.4 for the SOME/IP-only shape, the pool+mesh-rpc-client codegen reject, and the session-indexed dispatch SSoT.

**Deferred (may land in later phase after concrete motivation)**:
- External registries (Consul, etcd, mDNS) — the binding-placeholder surface does not preclude them but requires a separate adapter
- Priority-based cross-transport resolution (see §4.3 dynamic mode) — requires multi-transport binding per target

### Phase 6: Multi-session (Server-side instance pool)

Runtime support for a single SCE-generated process hosting N independent SCXML sessions, each representing one SOME/IP instance of a service. Scope is SCE-runtime-wide, not per-transport: the capability surfaces through the transport registry (`supports_multi_instance_server` flag), but the lifecycle / isolation / dispatch machinery lives in the C++ SCE runtime. Per `ARCHITECTURE.md` Principle 8, mesh is a C++-only capability; per-language expansion is case-by-case and gated on concrete demand, not a standing parity obligation.

**Motivation**. vsomeip fully supports one process offering multiple service instances (`routing_manager_impl.cpp` tracks per-(service, instance) state independently, handlers can dispatch by `msg->get_instance()`). SCE's earlier "one document = one state machine = one identity" runtime model was the constraint, not the transport. Phase 6 lifts that constraint for SOME/IP (and transports whose native routing provides peer-distinguishable inbound delivery) while preserving SCXML authoring unchanged: the same brake.scxml runs as one of N instances without source edits.

**Landed**:
- Deploy-time `server.instances: [...]` parse-accept on `supports_multi_instance_server: true` transports; other transports reject with `mesh/deploy-server-pool-not-supported`
- Codegen emission of `SOMEIP_SERVER_INSTANCES` as a fixed-size array, `N_SESSIONS` pinned to the list cardinality, `sessions_` pointer array replacing the legacy single `sender_` member as the dispatch SSoT (§10.9 invariant 7)
- `init()` loop: per-instance `offer_service` / `register_message_handler` / `offer_event` from one traversal of `SOMEIP_SERVER_INSTANCES`
- Inbound server callbacks (`rpc_pairs`, `fire_forget_events`, `field_access_pairs`) capture `server_instance`, resolve it to a session slot via `session_index_for_instance()`, and dispatch to `sessions_[session_idx]` through the existing admit layers (dedup, ordering, direct)
- Outbound response preservation — `create_response(original)` path in `handleServerResponse` unchanged
- Spontaneous notification — `publishEventgroupNotify(env, session_idx)` emits on the raising session's own offered instance (`SOMEIP_SERVER_INSTANCES[session_idx]`)
- Pool + any router-scoped RPC client (`<invoke type="sce:mesh-rpc">` or SOME/IP `<send>` RpcRequest) coexistence rejected at codegen with `mesh/codegen-pool-with-rpc-client-unsupported` (router-scoped correlation tables `invoke_correlation_` / `active_invokes_` / `pending_rpcs_` cannot safely alias across sessions — §10.9 invariant 8)

**Not in Phase 6 scope**:
- Author-visible session identity (`_event.session_id` or equivalent) — session_idx is internal; SCXML authors address peers through `machine_name` alone
- Cross-session SCXML communication primitives — a Phase 6 session is isolated; inter-session messaging still goes through `mesh-rpc` (same as inter-process today)
- Session hot-swap / live reload — Beyond-Phase-6 per the Future Direction list
- Multi-instance server on transports without peer-distinguishable inbound delivery (Zenoh's KeyExpr is not a peer identity) — the `supports_multi_instance_server` flag stays `false` for such transports
- Multi-router (cross-process) hosting of the same machine name — would require `(env.source, env.routing_id)` keying for §10.5 dedup / §10.6 ordering. §10.9 invariant 5 explains why pool topology preserves R2/R4/T3 correctness on `env.source` alone (router-scoped `seq_counter` + per-emit fresh UUID v7 envelope id + document-level liveliness aggregation); multi-router introduces distinct `routing_id`s under one source, which the current single-router pool does not. Not opened by current deploy.yaml grammar.

### Future Direction (Beyond Phase 6)

The following capabilities are explicitly deferred. They will be evaluated after Phase 1-6 are validated in at least one production domain:

- **Saga pattern** — distributed compensation transactions as a separate orchestration layer above SCE Mesh
- **Consistency modes** — strong/eventual consistency guarantees for cross-instance state
- **Formal verification** — model checking integration (e.g., TLA+, UPPAAL) for safety-critical certification
- **Hot reload** — runtime replacement of AOT state machines without service interruption

---

## 14. deploy.yaml Schema

Amended by ADR 0113 (decisions D1, D4, D6 and D7): `instances: open` and `members:` on a machine entry, below, read and refused as `docs/SCE_ACCEPTED_SUBSET.md` section 2.8 says.

Amended by ADR 0182 (decisions D1, D5 and D6): `transport: store` and its `window` on a binding, below, read and refused as `docs/SCE_ACCEPTED_SUBSET.md` section 2.8 says.

Amended by ADR 0243 (decision D2): `pull:` on an observed stream, below, read and refused as `docs/SCE_ACCEPTED_SUBSET.md` section 2.8 says.

Amended by ADR 0238 (order step 8): `inbound:` on an observed stream, below, and `transport: http_api` with its keys on a binding (§23.2), read and refused as `docs/SCE_ACCEPTED_SUBSET.md` section 2.8 says.

Revised in Session E (path B, 2026-04-14): deploy.yaml declares **topology and references to external infrastructure config**. Transport-native IDs (SOME/IP service/method IDs, Zenoh session parameters) are never duplicated in deploy.yaml — they live in `vsomeip.json`/`zenoh.json5`/etc. and are resolved by name at build time.

```yaml
# SCE Mesh Deployment Descriptor
version: "1.0"

topology:
  <device_name>:
    platform: linux | qnx | autosar | windows  # device-level build target hint
    target: x86_64 | aarch64 | arm32

    # Device-shared transport sessions. Each transport may reference an external
    # infrastructure config file (single source of truth for IDs).
    transports:
      someip:
        config: <path to vsomeip.json>   # OEM-supplied / ARXML-generated
        application_name: <name>         # matches vsomeip.json applications[*].name
      zenoh_keyexpr:
        config: <path to zenoh.json5>    # Zenoh-native session config
        # Any deploy-level overrides (mode, connect, listen) merge over the file.

    machines:
      <scxml_name>:
        source: <path.scxml>             # beside this file, or sce:std/...
        # ... or, for a child session that takes part in Mesh (§21), in place of
        # `source:` (exactly one of the two is written):
        invoked_by:
          machine: <machine_name>          # the parent, a machine of this device
          invoke: <invoke id>              # the literal id of the parent's <invoke>
        # A child entry carries the per-machine sections a host core reads
        # (bindings, dedup, ordering, outbound_buffer, ...) and none of its
        # parent process's (platform, scheduler, memory).

        # Per-machine platform descriptor (SCE Protocol-Synthesis RFC §5.K, Phase A2).
        # Optional. When present, `class` and `os` must be mutually admissible:
        # `class: mcu` admits os ∈ {bare_metal, rtos}; `class: ap` admits
        # os ∈ {linux, qnx, macos, freebsd, windows}. Numeric / required-when
        # checks on the cache and core-count fields land alongside their
        # codegen consumer in Phase A3+ (RFC §5.J / §5.E).
        platform:
          class: ap | mcu
          os: linux | qnx | macos | freebsd | windows | bare_metal | rtos
          has_dcache: true | false           # optional; consumed by §5.E cache-policy
          dcache_line_size: <integer>        # optional; bytes (e.g. 32, 64)
          has_speculative_prefetch: true | false   # optional; M7+ / A-class
          core_count: <integer>              # optional; >=1
          stack_budget: <integer>            # optional; bytes of stack the machine's threads are given (>=1).
                                             # A Rust machine's event payload, held whole in a frame, may reserve
                                             # no more in place, or the build refuses it
                                             # (codegen/inline-value-over-stack-budget); a machine that reserves
                                             # more is written with no by-value constructor, built only in
                                             # place. With none the budget is 2 MiB, the stack of a thread a
                                             # hosted Rust program spawns (ADR 0086 section 16.11). What a C++
                                             # machine holds on one stack at once, summed from its document, may
                                             # reserve no more either (the same code); with none the budget is
                                             # 512 KiB, the least macOS, Windows and glibc give a thread a program
                                             # starts, so a platform that gives less (musl's 128 KiB) states it
                                             # (ADR 0086 section 16.12)

        # Where a C++ machine keeps single values of its document (ADR 0086 sections
        # 16.1 and 16.12). Optional. A C++ machine holds each text, byte string and
        # list in itself, in the room of its bound; one named `grown` here is
        # allocated as it is filled, up to the same bound, with everything in it.
        # `variables:` names a <data> by its id, `events:` an event whose payload the
        # machine holds. The places of a child a machine starts are named under the
        # child's own entry, which its parent's run reads. Refused by name: a name
        # the document has no such place for, and `grown` on a machine of
        # `platform.class: mcu`, which allocates nothing (mesh/deploy-storage-invalid);
        # and either key for a machine generated in another language, or for an event
        # whose data nothing in the document reads (generate/unsupported-feature).
        variables:
          <variable id>: { storage: fixed | grown }  # `fixed` is what a machine does with no key
        events:
          <event name>: { storage: fixed | grown }

        # Per-machine scheduler descriptor (RFC §5.K, Phase A2). Optional.
        # `kind: cooperative` REQUIRES `worker_stack_budget` — the cooperative
        # worker drains `<send>` queues in a fixed stack frame and a missing
        # budget would let TLV-decode recursion silently overflow.
        scheduler:
          kind: tokio | cooperative | rt
          worker_stack_budget: <integer>     # bytes; required when kind=cooperative
          session_runtime:                   # optional; kind=tokio only (RFC §5.Q, Session runtime)
            drive: own-thread | worker-pool  # required in the block
            worker_threads: <integer>        # >=1; required with, and only with, drive=worker-pool
            rx_busy_poll_us: <integer>       # optional; >=1, <= tick_period_us when declared

        # The queries this machine serves (RFC §5.R, Queryables a machine
        # serves; ADR 0041). Optional. Rust codegen emits `{machine}_queryables.rs`:
        # the matching from a query key to the queryables that answer it, one
        # writer per reply into a caller-owned buffer, and the reply size bounds.
        queryables:
          - name: <code identifier>          # a variant and a type-name prefix; unique after PascalCase
            key: <chunks>                    # after the node prefix; `/`-separated, each chunk a literal,
                                             # `*` or `**` (no `$*`, at most 32 chunks); "" = the prefix
            reply:
              encoding: <type/subtype>       # e.g. application/json, text/plain
              body: <text>                   # exactly one of `body` (a fixed reply) ...
              document:                      # ... and `document` (a JSON object, needs application/json)
                - name: <code identifier>    # fields in this order
                  type: bool | u8 | u16 | u32 | u64 | i8 | i16 | i32 | i64 | string | array | object
                  nullable: true | false     # optional; an absent value is written as null
                  max_len: <integer>         # string: required, >=1, bytes before escaping
                  max_items: <integer>       # array: required, >=1
                  items: { type: ... }       # array: the element (no name)
                  fields: [ ... ]            # object: its fields, at most 8 levels deep

        # Per-machine memory layout (RFC §5.K, Phase A2). Optional. Region
        # attributes ride as raw strings; structural interpretation lives in
        # the §5.E placement consumer (Phase B+).
        memory:
          sram_regions:
            <region_name>:
              base: <integer | hex>
              size: <integer>
              attr: [<attr>, ...]            # e.g. [dma_coherent, cacheable]
          dma_channels: [<channel_id>, ...]

        # Checkpointing and durable receipt (§10.11, ADR 0045). Specified,
        # NOT parsed yet: until ADR 0045 step 6 the parser refuses both keys
        # as unknown, so no deployment builds with a promise nobody keeps.
        persistence: checkpoint            # optional; the host core checkpoints this
                                           # top-level machine and its invoked children
        receipt:                           # optional; both fields required when present
          window: <integer>                # >=1; envelopes held unacknowledged per target (256)
          retry_ms: <integer>              # >=1; resend a held envelope after this long (1000)

        # A keyed pool of sessions on a host core (§14.4, "Keyed session
        # pool"; ADR 0107 D3). Optional; both fields required when present.
        # Served by the Rust host core; every other backend refuses it.
        sessions:
          key_from: data.<field> | client | none  # where an envelope's key is read; none: one session
          idle_ms: <integer>               # an idle session is saved and dropped after this

        # An open set of instances (docs/adr/0113, D1): any number of copies of
        # the machine run, each an instance, and a sender of it is the pair
        # (machine, instance). Optional, with one value. Refused beside
        # `sessions:`, `server:` or `invoked_by:`, in a `partitions:` entry,
        # with a causal binding, and with a binding on any transport but
        # `https` (`mesh/deploy-invalid-instances`). Served by the Rust host
        # core; every other backend refuses the deployment.
        instances: open
        # The terms a server holds the instances of an open machine to
        # (docs/adr/0113, D4 and D6), required beside `instances: open` and
        # refused anywhere else, none defaulted (`mesh/deploy-invalid-members`):
        # how long a member a session kept a message of lives past its last
        # exchange, how long one no session kept yet (and an offer) lives, and
        # how many stand at once. `max_subscriptions` (docs/adr/0152, D8): how
        # many subscriptions one member holds at once, written exactly when an
        # audience of a `subscribable:` admits the machine. `person`
        # (docs/adr/0116, the amendment of 2026-12-27): how long an offer waits
        # for its proof of a person, and whether an instance may join without
        # one, written exactly when a generated server (`servers:`) is proved
        # the person on its binding to the machine.
        members: { lease_ms: <integer>, provisional_ms: <integer>, max_instances: <integer>, max_subscriptions: <integer>, person: { login_ms: <integer>, proof: required | accepted } }

        # The event journal (docs/adr/0114). Optional, on a keyed pool alone.
        # `journal: true` (D1): the sessions keep a journal of the facts their
        # document says with `<send type="sce:journal">`, appended by the
        # write that keeps each checkpoint. `follows:` (D4): the journals the
        # sessions take in, each a machine of the same device that keeps one,
        # or a stream of `streams:`, delivered in order to the session
        # `sessions.key_from` (a `data.<field>`) names, or to the one session
        # of a pool whose `key_from` is `none`. A machine does not follow
        # itself (`mesh/deploy-invalid-journal`).
        journal: true | false
        follows: [<machine or stream>, ...]

        # The values clients may subscribe to (docs/adr/0152, D1, D8 and D9).
        # Optional, on a keyed pool alone (`mesh/deploy-subscribable-not-durable`).
        # `value`: a published variable of the document, or one that holds a
        # view. `audience`: `viewer`, any member of a binding of the machine,
        # each given the value of a view with a viewer for itself, or the open
        # machines, each joined to this one by a binding of each side, whose
        # instances may subscribe (`mesh/deploy-subscribable-audience-not-open`
        # for one that is not open). The bounds have no default: the removal
        # markers a changelog keeps, how long one is kept, and, beside `viewer`
        # alone, the viewers whose values are kept at once
        # (`mesh/deploy-invalid-subscribable`). Only the Rust host core serves
        # one (`mesh/codegen-subscriptions-unsupported` on every other backend).
        subscribable:
          - { value: <variable>, audience: viewer | [<open machine>, ...], tombstones: <integer>, tombstone_retention_ms: <integer>, max_viewers: <integer> }

        # The views clients may read by pages (docs/adr/0194, D7 and its
        # amendment of 2026-12-27). Optional, on a keyed pool alone. `value`: the
        # variable of the document that holds a view with a page. `event`: the
        # request a page is asked for by, answered by the host as
        # `service.response.<name>`, on which the document takes no transition.
        # `audience`: the open machines whose instances may ask, or `viewer` for
        # a view with a viewer, who is then taken from what the server itself
        # knows of the asking instance (`viewer: principal`): the instance, or
        # the person it acts for, of the kind `kinds` says the person's issuer
        # vouches for; or whom that instance quotes (`viewer: quoted`), where
        # its machine is one `by` lists, which judged them itself and signs what
        # it sends (§mesh-22.9): a principal of a kind of `kinds`, or the one
        # principal of a kind written `single`. Beside `viewer` alone: how many viewers are kept at once
        # and how long past the last read. `waiting_reads`, exactly where
        # `sessions:` names a `position_from`: how many reads of one viewer wait
        # at once. No bound has a default, and what does not fit is
        # `view/readable-mismatch`.
        readable:
          - { value: <variable>, event: service.request.<name>, audience: [<open machine>, ...], waiting_reads: <integer> }
          - { value: <variable>, event: service.request.<name>, audience: viewer, viewer: principal, kinds: { <kind>: <issuer> }, max_viewers: <integer>, read_hold_ms: <integer>, waiting_reads: <integer> }
          - { value: <variable>, event: service.request.<name>, audience: viewer, viewer: quoted, by: [<open machine>, ...], kinds: { <kind>: <issuer> | single }, max_viewers: <integer>, read_hold_ms: <integer>, waiting_reads: <integer> }

        bindings:
          "<target_id>":
            transport: someip | can | zenoh_keyexpr | shm | dds | dbus | grpc | ...
            # For named-entity transports, use NAMES that resolve against the
            # external config. Never inline numeric IDs.
            service: <name>              # someip: resolves to service_id + instance_id
            key: <zenoh key expr>        # zenoh_keyexpr: literal key (no external resolution needed)
            codec: json | cbor | typed | raw  # optional; default 'json'. See "Codec schema
                                              # gate" below — `typed` requires per-event
                                              # schema in events.yaml.
            receipt: transport | durable # optional; default 'transport'. §10.11; a Mesh-core
                                         # key like `ordering:`, not a `qos:` one. NOT parsed
                                         # yet (ADR 0045 step 6).
            window: <integer>            # transport: store alone; >=1, default 1024: the most
                                         # envelopes its queue holds not taken in (§14.4,
                                         # "Bound over the store"; ADR 0182 D6)
            delivery: causal             # optional; §10.12. A causal broadcast group; refused
                                         # beside `ordering:`. Built on the Rust, C++,
                                         # Kotlin and Swift cores (§10.12 "Status").
            group:                       # required with `delivery: causal`, refused without
              name: <group name>
              view: [<device>/<machine>, ...]  # the initial view, epoch 0; 1 to 64 instances
            events:
              "<scxml event name>":
                method: <name>           # someip: resolves to method_id
                event_group: <name>      # someip event: resolves to event_group_id + event_id
                getter: <name>           # someip field getter
                setter: <name>           # someip field setter
            qos:
              <transport-native-key>: <value>  # DDS reliability, SOME/IP protocol, etc.

        # Machine-lifetime event subscriptions (always-on sensors).
        # Codegen emits subscribe at init, unsubscribe at shutdown.
        subscriptions:
          - event: <scxml event name>
            source: "<target_id>"

        # Optional explicit pattern override. Scope: user declaration only.
        # By default sce-build INFERS pattern from the event-name convention
        # (service.request.* → RpcRequest, service.response.* → RpcReply,
        #  event.notification.* → EventNotify, field.get.* → FieldRead,
        #  field.set.* → FieldWrite, field.notify.* → FieldNotify,
        #  event.subscribe.* → EventSubscribe, event.unsubscribe.* → EventUnsubscribe,
        #  everything else → FireForget).
        # Use this block ONLY when:
        #   - An event name falls outside the convention and must be classified.
        #   - The author wants RpcRequest↔RpcReply pairing for events whose
        #     names don't follow the "service.request.X ↔ service.response.X"
        #     mirror (e.g. service.request.compute_force ↔ force.computed).
        # Inferred classifications CANNOT be overridden: declaring a different
        # `kind:` for an event whose name matches a convention is a build error.
        patterns:
          "<scxml event name>":
            kind: RpcRequest | RpcReply | EventSubscribe | EventUnsubscribe |
                  EventNotify | FieldRead | FieldWrite | FieldNotify | FireForget
            paired_with: "<other event>"   # REQUIRED iff kind == RpcRequest and
                                           # the response event name does not
                                           # follow the "service.response.X" mirror.
                                           # REJECTED for other kinds.

# Aggressive distribution: partition a single machine across multiple
# processes along W3C-orthogonal axes (parallel regions and <invoke> children).
# Omit `partitions:` entirely for default single-process execution per machine.
# See §16 for the partition distributability rule and §14 schema details.
partitions:
  <partition_name>:                      # process identity (CI harness / deploy)
    device: <device_name>                # where to run; defaults to first device
    machines: [<machine_id>, ...]        # machines whose pieces this partition hosts
    contains:
      parallel_regions:                  # child <state> IDs directly under <parallel>
        - machine: <machine_id>
          region: <state_id>
      invokes:                           # <invoke> ids (including synthesized
        - machine: <machine_id>          # <parent>__sce_synth_invoke__<id> from §9.6.6
          invoke: <invoke_id>
    hosts_parallel_roots:                # <parallel>s this partition is the root for.
                                         # Required on exactly one partition per distributed
                                         # <parallel> (rule 12). Implicit for a <parallel>
                                         # whose regions all live in one partition; may be
                                         # omitted in that degenerate case.
      - machine: <machine_id>
        parallel: <parallel_state_id>    # id of <parallel> element in the named machine
    transport_binding: <transport_name>  # inter-partition traffic within same machine
                                         # (defaults to device-shared transport of kind tcp/shm)
    barrier_timeout_ms: <integer|null>   # per-partition parallel-final barrier timeout
                                         # (§16.5). null = infinity (W3C normative default).
                                         # Applies only to partitions that claim at least one
                                         # <parallel>'s root via hosts_parallel_roots: above;
                                         # a value on a partition with no claim is a rule 12
                                         # configuration error (see §16.5 for the runtime
                                         # consumer that this field gates).

# Observed streams of the event journal (docs/adr/0114, D6): another system's
# facts, which no session says and a machine takes in by `follows:`.
# Optional. A stream's name is a letter, then letters, digits, `_` or `-`, and
# no machine's (`mesh/deploy-invalid-journal`).
#
# `pull:` (docs/adr/0243, D2): the one machine whose sessions read the other
# system's changes and append them, a keyed pool of this deployment whose
# document calls an operation of a seam that pulls, `sce:observes` naming the
# stream. Optional: a stream without it is written by an adapter the
# application writes (`JournalStore::observe`), and one with it may be given
# entries by such an adapter as well. Every schema of a pulled stream marks the
# field that holds the source's time of change, `sce:valid-time="from"`.
#
# `inbound:` (docs/adr/0238, step 8): the other direction, in which the other
# system calls and the machine answers: the one machine whose document says the
# stream's entries, a keyed pool of this deployment with a binding on
# `transport: http_api` (section 23), over which the other system calls, by `<send
# type="sce:journal" sce:origin="..." sce:version="...">`. The document names no
# stream. Never beside `pull:`, and a machine is the `inbound` of one stream.
# Every schema of the stream is said by the document and marks its valid time.
streams:
  <stream_name>:
    schemas: [<path to an event schema>, ...]   # at least one, each once
    pull: <machine>
    inbound: <machine>                          # in place of `pull:`, never beside it

# The most ticks one macrostep of any machine this deployment places may cost,
# the deadline of a reaction (docs/adr/0169, D2 item 5). Optional; a positive
# number. A machine whose macrostep costs more is refused where it is
# generated (`obligation/cost-over-budget`, at `generate`), beside the budget
# its own document declares (`<sce:budget ticks="N"/>` under `<scxml>`).
reaction_budget_ticks: <integer>

# The languages the application shows its messages in (docs/adr/0158, D5), each
# a language identifier in its canonical form and named once, and the one a
# person is shown whose own languages are none of them. Optional. Every message
# set the build's catalogs are of has a catalog each supported language reaches,
# in it or in a language along its CLDR parent locales, and every message it
# reaches is held to that language (`validation/message-catalog`,
# `validation/message-argument`). Absent, the catalogs are held to each other
# alone: one to a language, each inheriting from the nearest.
languages:
  supported: [<language>, ...]                # at least one
  default: <language>                         # one of `supported`

events: <path to events.yaml>          # Event payload type definitions
```

### 14.4 Binding value-field placeholders

A binding value field may carry `{name}` tokens that are substituted at runtime from `<send>` / `<invoke>` `<param>` values. This is the only mechanism SCE Mesh adds above transport-native routing; see §3.3 for the design invariant ("SCE does not reimplement transport discovery"). The SCXML author writes a single `<param name="id" expr="...">`; deploy.yaml decides whether that param feeds a Zenoh KeyExpr substitution or a SOME/IP instance selector, without any SCXML change.

**Grammar.** A placeholder is a `{` followed by a non-empty identifier (`[A-Za-z_][A-Za-z0-9_]*`) followed by a `}`. `{` and `}` literals are not escapable; this may be revisited if a transport's value space ever requires a literal brace, but today no supported transport does.

**Placeholder carriers** (where substitution is legal today):

| Transport | Binding field | Substitution source | Substitution target |
|---|---|---|---|
| zenoh_keyexpr | `key:` | `{name}` tokens in the value | The KeyExpr string at `session.put` / `session.get` call site |
| DDS | `topic:` | `{name}` token in the value (must resolve to a member of `members:`) | The topic name each member's `Dds::Client` was built on |
| SOME/IP | `instance_from: <param-name>` | the named `<param>`'s runtime value (must be a member of `instances:`) | `message->set_instance(...)` argument |

All three mechanisms converge on "binding references a `<param>` name". Zenoh and DDS embed the reference syntactically inside their address field; SOME/IP names it via an explicit binding field (`instance_from:`) because the instance_id is a typed `uint16_t`, not a string. A referenced `<param>` name that no `<param>` supplies at the call site is a build-time error (`mesh/topology-pool-param-name-missing`). Reserved `_mesh_*` param names (§9.5) never supply placeholders.

**Two independent axes.** A pool is described by the transport registry's `pool_shape` (None / Open / Bounded — must the member set be declared up front?) and `pool_member_carrier` (None / TypedInstanceId / StringSegment — what *is* a member?). They are orthogonal, and all three realised transports occupy distinct cells: Zenoh is Open + StringSegment, DDS is Bounded + StringSegment, SOME/IP is Bounded + TypedInstanceId. The shape decides *whether* an enumeration is required; the carrier decides *which key* carries it (`members:` for string segments, `instances:` for typed instance ids) and *how* the runtime value is selected (`{name}` embed vs `instance_from:`). Folding the two would reject DDS, whose shape matches SOME/IP and whose carrier matches Zenoh.

**Transport capability gating.** A binding may carry placeholders only if its transport declares a non-`None` `pool_shape` in the registry. Today:

- **Zenoh** — Open + StringSegment. The KeyExpr substitution is validated only for placeholder grammar; the resulting string is passed to Zenoh's native routing which delivers to whichever peer has a matching subscriber. Nothing is enumerated, so `members:` on a Zenoh binding is rejected — a declared set nothing reads is indistinguishable from one that took effect.
- **DDS** — Bounded + StringSegment, with a `members: [<string>, ...]` list. The constraint is discovery, not addressing: `Dds::Client` takes its topic as a runtime string, but a writer created at invoke time has not matched when the first sample is written and a VOLATILE writer drops that sample with no error (`Client::waitForServer` exists precisely because of this). Codegen therefore substitutes each member at build time and builds that member's endpoints at `init()`, and the runtime value selects among endpoints that already exist. A value outside the list fails closed exactly as the SOME/IP arm does. Because the member list enumerates the values of one placeholder, a bounded binding embedding more than one is rejected (`mesh/deploy-pool-invalid-placeholder`) — the member set of a multi-placeholder address is a product the list cannot express.
- **SOME/IP** — Bounded + TypedInstanceId, with an `instances: [<int>, ...]` list. vsomeip's `request_service(SERVICE, ANY_INSTANCE)` does not actually subscribe to every instance — it requests instance `0xFFFF` as a specific instance. Codegen emits one `request_service(SERVICE, i)` per declared instance at `init()`; the runtime placeholder value is validated against the list and fails-closed with `error.execution` + `reason=INVOKE_SRC_NOT_FOUND` (§9.5 three-tier error table, §10.7.1) if out of range — no `vsomeip::message->send()` is called, so no wire `RpcStatus` is involved.
- **custom_tcp** / **shm** / **local** / **can** — `pool_shape: None`. These transports have no runtime routing layer; adding one would be middleware-SD reinvention (§3.3). Any binding on these transports carrying a placeholder is rejected at parse time (`mesh/deploy-pool-not-supported-by-transport`).

**Carrier mismatch is a parse-time reject.** Writing one carrier's syntax on the other carrier's transport — `instances:` on Zenoh or DDS, `members:` on SOME/IP, `instance_from:` on a string-segment transport — is rejected with `mesh/deploy-pool-binding-field-not-supported`, whose message names the syntax that transport does read. The rejection exists because the alternative is silence: the key parses, is stored on the binding, and reaches no consumer, so the author ships believing the pool took effect.

**Bounded client pool schema.** A bounded pool must enumerate its members, through the key its carrier reads: `instances: [<int>, ...]` on SOME/IP (paired with `instance_from:`), `members: [<string>, ...]` on DDS (paired with the `{name}` embed in `topic:`). Missing list is `mesh/deploy-pool-missing-member-list`, whose message names the key the transport expects; empty list is `mesh/deploy-pool-empty-member-list`. The runtime send path validates the resolved placeholder is a member of the declared set before dispatch — SOME/IP before `message->set_instance`, DDS before selecting the member's pre-built `Dds::Client`; out-of-range values raise `error.execution` with `reason=INVOKE_SRC_NOT_FOUND` per §10.7.1 (pre-envelope setup fault — see the §9.5 three-tier error table). Both are *client-side* pools — the sender selects which member to invoke among the declared set.

**Both dispatch paths resolve the placeholder, through one resolver.** §3.3 and §14 say a placeholder is resolved at `<send>` / `<invoke>` time, and both are dispatch paths in the generated router: `<invoke type="sce:mesh-rpc">` enters `invokeMeshRpc`, a plain `<send target="#X">` enters `route_send`. Codegen emits one resolver per pool binding — `buildPoolKey_<target>` for a string-segment carrier, `resolvePoolInstance_<target>` for a typed-instance one — and both paths call it, so a member value one path accepts cannot be one the other rejects. The `<send>` leg is the one that cannot be caught by inspection: an unresolved Zenoh KeyExpr keeps its literal `{name}` chunk and is `put` to an address no peer subscribes to, which Zenoh accepts and drops without reporting; an unresolved SOME/IP instance id is not absent but the binding's declared default, so the request is delivered in full to a member the author did not address. Both are proven at runtime rather than at compile time (`mesh_zenoh_pool_send_runtime`, `mesh_someip_pool_send_runtime`), because a header that renders correctly is exactly what both failures look like.

**A pool cannot be combined with a dispatch that has no member to read.** Two deploy.yaml features dispatch on a binding without an author `<send>` / `<invoke>` to take the member from, and each is rejected at parse time with `mesh/deploy-pool-dispatch-without-member`, naming the conflicting key:

- `outbound_buffer:` (§10.10) holds sends until a readiness signal fires, but readiness is *one* signal per binding — a SOME/IP `(service, instance)` availability handler, a Zenoh publisher's matching status — and a pool has one address per member. The gate asks the registry (`TransportDescriptor::buffers_outbound`) rather than testing the transport name, so a pool on a transport the buffer does not instrument (DDS today) stays legal.
- `subscriptions:` (§mesh-13) issues its subscribe at `init()` from an envelope the router builds itself. It carries no `<param>`, so no member is resolvable. Matched per binding: a pool on `#a` says nothing about a subscription whose source is a non-pool `#b`.

**Server-side multi-instance — SOME/IP pool.** A machine acting as a SOME/IP server may declare `server.instances: [<int>, ...]` to host N independent offered instances of the same service on one router. Codegen emits a fixed-size `SOMEIP_SERVER_INSTANCES` array, `TransportRouter::N_SESSIONS` matches that cardinality, and the `sessions_` pointer array is sized accordingly (caller supplies N `SenderEngine*` pointers at construction). Non-pool deployments keep `N_SESSIONS == 1` and behave exactly as before. At `init()` every declared instance gets its own `offer_service` and per-method `register_message_handler`; inbound callbacks resolve `msg->get_instance()` to a session slot via `session_index_for_instance()` and dispatch there. Spontaneous notifications (`field.notify.*` / `event.notification.*`) emit on the raising session's own offered instance via `publishEventgroupNotify(env, session_idx)`, so client subscribers pinned to a specific instance see only their bound session's events.

- **Transport capability**. Only transports whose registry entry sets `supports_multi_instance_server: true` accept `server.instances:` at parse time — today SOME/IP alone. Other transports reject the list with `mesh/deploy-server-pool-not-supported` because their inbound delivery has no peer-identifying discriminator (Zenoh's KeyExpr is not a peer identity; custom_tcp / shm / local / can have no runtime routing layer at all). Dropping the list or switching to a SOME/IP transport opens the pool.
- **RPC client coexistence**. Pool + any router-scoped RPC client on the same router is rejected at codegen with `mesh/codegen-pool-with-rpc-client-unsupported`. Two rejection shapes share one diagnostic code (distinguished by the `kind` payload):
  - **`<invoke type="sce:mesh-rpc">`** — `invoke_correlation_` + `active_invokes_` are router-scoped (§9.5 "one live correlation entry per invoke_id" invariant).
  - **SOME/IP `<send>` RpcRequest** — `pending_rpcs_` is the router-scoped `correlation_id → reply-event-name` map; the generated client-side receive handler dispatches the matched reply to `sessions_[0]` unconditionally, so cross-session reply misrouting would be silent under a pool router. Zenoh RpcRequest is unaffected because `session.get()` on_reply closures correlate natively per query handle, not through a shared table.
  
  The rejection is mechanical in both shapes: either remove the RPC client site(s) from this machine or reduce `server.instances:` to a single entry. Split across deployments is fine — the rejection is per-router, not per-deployment. See §10.9 invariant 8 for the structural argument against aliasing.
- **Self-echo filtering remains router-scoped**. `routing_id` (§10.9) is generated once at ctor time and shared across the pool's N sessions. Every current self-echo site (Zenoh server put-sub) is already excluded from the pool shape (Zenoh's `supports_multi_instance_server = false`), so the single router-scoped identity is sufficient for every Phase 3 shape. If a future backend gains both pool support and a self-echo path, the echo gate would need to migrate to session granularity — but the codegen reject above keeps that extension from landing silently.

**Keyed session pool — a host core (`sessions:`).** Amended by ADR 0107, decision D3. The host-core counterpart of the server pool above, with an open set of keys instead of a declared list of instances: a machine entry may declare

```yaml
sessions:
  key_from: data.<field> | client | none  # where an envelope's key is read; none: one session
  idle_ms: <integer>                # an idle session is saved and dropped after this
  max_live: <integer>               # optional, 100000: sessions held in memory at most
  max_inbox: <integer>              # optional, 64: envelopes waiting in one session's inbox
  commit_delay_us: <integer>        # optional, 0: how long a commit waits for more writes
  position_from: data.<field>       # optional: where what it is asked carries a position of what it follows
  tables: rows                      # optional: the store keeps the machine's maps and sets by their rows
```

and the host core serves the machine as a pool of sessions, one per key. `key_from: data.<field>` reads the key from a top-level field of the envelope's data; `key_from: client` reads it from the name of the peer whose link the envelope arrived on. `key_from: none` reads no key (amended by ADR 0114, decision D4, 2026-11-28): the pool keeps one session, whose key is the empty key, and every input it takes is that session's, a request a client sends and an entry of each journal and observed stream it follows alike, so the read model of a whole deployment follows journals whose entries share no field without a field added to every fact to route it; a key read from an envelope or an entry is never empty (a pool refuses one), so the empty key is one no other source gives. That session starts with its process (amended by ADR 0114, decision D4, 2026-12-27): where the store holds none and no other process leases its key, the pool's first look at what is due starts it, so a machine that acts before it is asked anything, one that pulls an outside source or sends after a delay, begins; one that ended starts again at its next input or with the next process. A request whose key names no session in memory loads the session the host's session store holds for it (a restore), or, when the store holds none, starts the machine from its initial datamodel. Each session is a session tree of its own, with its own engine, its own endpoint and its own inbox (ADR 0084), so the requests of one key are taken one at a time in the order they arrived and run to completion each, and the sessions of different keys run in parallel. A limit one key's requests must respect (how many members a key admits) is therefore a rule inside one session and needs no lock. A reply carries the machine's name as its source and goes back on the link its request came in on, as for any machine; a reply to a request a session sent reaches that session by the request's `invoke_id`, whatever key its data names.

- **Lease and fence.** Before a process serves a key it takes the key's lease in the session store, and every save carries the lease's fence, so two processes never both write one session. A lease is renewed on a timer below its length. A process whose lease is lost (taken over, or a renewal refused) drops the session without saving it. What waits for the key then, or arrives while another process holds it, reaches no session and is told as a shed envelope is (below; amended by ADR 0248, decision D5): for a host that acknowledges by receipt it is lost and its sender carries it again, and for a host that does not a request is answered `RpcStatus::Unavailable`, which tells the client to try again. A request whose key cannot be read (its data lacks the field, the value is neither a text nor an integer, or it is longer than the key's bound) is answered `RpcStatus::InvalidArgument`; any other envelope without a key is dropped and told to the host.
- **Saving and idling.** A session is kept as its checkpoint (§10.11): its machine's saved state and its endpoint's state (the duplicate window, the replies a duplicate request is answered with, what waits for a link or out a backoff) in one document. After each input that took an envelope in or ran a macrostep the pool takes one in the three steps of §10.11: the machine saved and its endpoint sealed with the checkpoint's number, the write to the session store with compare-and-set on its version, under the fence, together with the checkpoint's earliest due (`Checkpoint::earliest_due`, the least of the tree's waiting sends and host-run invocations' deadlines, or at once while the checkpoint holds what its endpoint has not released or a call of a seam that runs, §10.11), and, once the write answered, the endpoint told the checkpoint is durable, which releases what the input made. The writes of the sessions of different keys are committed together (amended by ADR 0109, decision D15; §10.11): the pool hands each to a committer of its store, which writes what was handed to it since its last commit in one transaction and answers each write once that transaction is durable, a write refused for its version or its fence refused alone; a leader waits `commit_delay_us` microseconds before it takes its batch (default `0`, no wait; at most `100000`). Nothing a session sends, a reply included, leaves before a checkpoint that holds it is durable; a reply whose write failed leaves with the next checkpoint written. Nothing a session took in is acknowledged before then either: a host whose binding acknowledges what it carries (the `https` binding's `200`, §22) hands the pool each envelope with its receipt (`Pool::receive_with_receipt`) and, once the sessions the keys name have run, asks by the receipts of all an exchange carried whether it may acknowledge it (`Pool::acknowledge`). The run settles it when a durable checkpoint holds what the session made of it, leaves it pending while the write failed (the copy the sender carries again drives the next checkpoint, and the duplicate window drops the copy), and loses it when the session is dropped first, its lease lost or the fence refusing its write. An envelope the pool drops for good without a session (bytes that are not an envelope, a reply to no request) is settled. A request it refuses for good (`InvalidArgument` for a key or a position, `InternalError` for a session it cannot build) is answered as its exchange is acknowledged and not before, and an envelope no session took in for what passes by itself is lost, a request answered by nothing (amended by ADR 0248, decision D5): an exchange not acknowledged is carried again whole, and a request answered in it would be made again after its client was told that it failed. To a client that goes on without some of what it carried, the exchange names such an envelope and acknowledges the others (`Pool::acknowledge_in_part`, §22.3; the amendment of 2026-12-28). A receipt is per envelope rather than a checkpoint number because a key's numbers start again when its session ends or is taken over. A session that had no event for `idle_ms` and holds nothing pending (no request waiting for its answer, no transmission waiting out its backoff, nothing buffered for a peer that is not ready, nothing held for a checkpoint or an acknowledgement) is saved as a clean checkpoint, dropped from memory, and its lease released. Its next request restores the machine and its endpoint, so a duplicate of a request it answered before is answered with the first reply, and, the checkpoint being clean, the restore raises no `RESTORED` (§16.7 row 17); a session restored after the process that held it failed raises it for each source that row names. A session out of memory whose earliest wait comes due is loaded again, and its restore arms the send as format 3 already does. A session whose machine reaches a top-level final state is removed from the store, what its last input sent leaving once the removal answered, and the next request for its key starts a new one.
- **What a write costs a session that holds tables** (amended by ADR 0249, decisions D1 and D5). A session is written whole after each input that changed it, so one that holds a large `map` or `set` writes all of it for a change of one entry. `tables: rows` keeps every `map` and `set` variable of the pool's machine by its entries: a write carries the ones put and removed since the last write known to be kept, in the transaction of the checkpoint and under the same fence and version (§10.11), and what the document sees is the same. The deployment names no table, since it may not have written the document; a map inside a record, a list, the value of a view, a `map` or a `set` whose entries hold a reference to a blob (ADR 0153, D4) and the variables of a session the machine invoked stay in the checkpoint. The key may be added and taken away: a session the store holds in the other form is restored from it, and takes the form of the build at its own next write, which writes each table whole once. The memory a session takes and the time of a restore are of the size of its tables either way.
- **What a pool holds in memory is bounded** (amended by ADR 0109, decision D1). At most `max_live` sessions are in memory: at the bound, the session idle longest that holds nothing pending is saved as a clean checkpoint and dropped to make room, and when none can be, an envelope for a key not in memory is shed. At most `max_inbox` envelopes wait in one session's inbox, and one past it is shed the same way. A shed envelope reaches no session: for a host that acknowledges by receipt (`Pool::receive_with_receipt`, the `https` binding) it is lost, so the exchange is answered `503` and the client carries it again, and no reply tells the client of a request it will send again; for a host that does not (`Pool::receive`), a request is answered `RpcStatus::Unavailable` and anything else is dropped and told to the host (`PoolError::Shed`). No new `RpcStatus` is added. An envelope the store was away for, as a session was saved to make it room or as its own was loaded, is told in the same two ways, with the store's reason, and is no shed (amended by ADR 0248, decision D4), and so is one whose key another process holds (decision D5). A session out of memory whose wait comes due is loaded only while the pool holds fewer than `max_live`, and the rest at a later look. **A session is kept only once its document keeps it**: one started for a key the store holds nothing for is provisional until its first run ends, and if its machine reached a top-level final state in that run it is never written, and what the run sent leaves at once, since nothing durable changed; a document that answers and finishes on a key it does not know costs one run in memory, which the edge's rate bounds (§22.4), and the store is written only for keys a document chose to keep.
- **What a follower's decision had read** (amended by ADR 0116, decision D5). A machine that follows journals (`follows:`, ADR 0114 D4) decides on what its sessions took in of them, and a removal in a followed stream (a person put out of a group) has an order: a fact a session says records, beside who it was said for, the position of each journal the session follows that its checkpoint holds (`Fact::read`, `JournalEntry::read`), the decision's read set. A request may carry a position of the journals the pool follows, which an earlier answer told (the position an observation was kept at, say), in the field `position_from` names; the pool holds it in its session's inbox, behind which the session's later envelopes keep their order, until the mark the store keeps of the pool's reader has passed it, so the request is decided on every entry at or below it (Pang et al. 2019, the zookie: a change made after a removal is not judged by the list before it). The session takes in the entries the reader hands it past what waits, beyond `max_inbox` while an envelope of it waits, since the mark waits for them. A position above the journal's horizon was told by no answer and would never be passed: a request that carries one, or a field that holds no unsigned integer, is answered `InvalidArgument` and anything else is dropped and told to the host. An envelope a machine bound over the store sent (`transport: store`) carries its position in the same field and waits the same way, the later envelopes of its queue behind it, and one whose position will not come is refused by the session it was sent to, which tells the session that sent it (`sendRefused`, §16.7 row 21; amended by ADR 0116, "Amendment of 2026-12-25"). The position an answer tells is the one the session has taken in, which its document reads as `_x.position` (`docs/SCE_ACCEPTED_SUBSET.md` section 2.15): the greatest position of the entries its checkpoint holds, told to the machine before the turn each entry begins and again as the session is restored. A stop answers what still waits `Unavailable`, and its sender carries it again.
- **Build-time checks.** `key_from` is `client`, `none` or `data.` followed by a field name, `idle_ms` is a number a Mesh core can count to, `max_live` and `max_inbox` are at least 1, `commit_delay_us` is at most 100000 (a tenth of a second, PostgreSQL's own bound on `commit_delay`), and the section stands beside no `server:` block (one machine is one pool), no binding with `ordering: required` (a link's sequence counts every envelope of the link, which the pool spreads over its sessions), no binding with `delivery: causal` (a pool would be as many replicas as it holds sessions), and no binding under `receipt: durable`, its own or another machine's to it, but an `https` binding the pool accepts (§10.11 keeps a durable stream per peer name in each router, and every session sends under the machine's one name from a router of its own, so two sessions would number one stream twice and the other end drop one's envelopes as repeats of the other's; on the accepting `https` binding the store numbers each client's outbox whatever session wrote to it); `position_from` is `data.` followed by a field name other than the key's, on a machine that follows journals; each is refused as `mesh/deploy-invalid-sessions` when the deployment is read, and so is a word for `tables` other than `rows` as a value the key does not take. A child session's entry (`invoked_by:`) declares no `sessions:` (`mesh/deploy-child-entry-shape`), and a keyed pool is a pooled parent for `mesh/deploy-child-pooled-parent`. When the machine is generated, a `data.<field>` key is checked against every event that carries it: each `service.request.*` the machine's transitions name, each entry it follows, and each event a machine bound to it over the store sends it by its name (ADR 0182, D2; amended 2026-12-25), so a pool may serve no request. Each has an event schema the document imports, the schema declares the field, and the field is a key, a `string[N]` whose bound is at most 256 bytes or an integer; otherwise `mesh/deploy-sessions-key-not-in-request`. The largest bound becomes the key's bound in the peer table. A pool keyed by `client` takes 256 bytes. A pool whose `key_from` is `none` reads no field of a request or an entry, and its one key, the empty key, takes 0 bytes; an entry it follows whose schema the document does not import has no record to be read by, and is refused as `mesh/deploy-invalid-sessions`. The field `position_from` names is declared by at least one of those requests, or by an event the document of a machine bound to the pool over the store sends it, as a `uint64` or an `optional<uint64>` in each that declares it (one that does not declare it carries no position); otherwise `mesh/deploy-invalid-sessions`. `tables: rows` on a machine whose document declares no `map` and no `set` it can keep so, or is of another data model than `sce-static`, which declares none, is `mesh/deploy-invalid-sessions` too (ADR 0249, D8), and in a deployment whose pool a host without a store keeps it is refused as the other keys of a store are.
- **Implementations.** The Rust host core serves it: `sce_rust_mesh::pool`, over the `SessionStore` contract of `sce-rust-session-store`, its peer table's `Machine::sessions` carrying the key source, the key's bound, `idle_ms`, `max_live`, `max_inbox`, `commit_delay_us`, the journals it follows (`follows`, each kind of their entries with the record it is read by: `peers::Follows`, `peers::FollowedEntry`) and the field a request's position of them is read from (`position_from`), its checkpoints committed through `sce_rust_mesh::commit::Committer`. A host with no allocator and no session store, a C11 one or a Rust one generated `--no-std`, keeps the pool in storage it lends (amended by ADR 0113, decision D7, on 2026-12-05): the runtime's pool (`sce_rust_runtime::keyed_pool`, the C11 runtime's `sce/keyed_pool.h`, the two held to one table, `tests/mesh/keyed_pool_bounded.json`) over a run of slots the host lends, at most `max_live` of them, each holding one instance and its key, keyed by the name the host gives each input (`key_from: client`, a link, a row or a stream) or by none (`key_from: none`). The build writes the machine's plan beside it (`<machine>_keyed_pool.rs`, `<machine>_keyed_pool.h`), read from the same resolution of the section the peer table is written from. What a document sees is the rule above: a new key starts the machine and its input is then delivered to it, the inputs of one key reach one instance in order, each run to completion, an instance whose run reaches a top-level final state is removed and its slot freed, and an empty key or one past its bound reaches none. The one instance of `key_from: none` starts here at its first input and not with its process, since the host hands the pool every input, and hands it the first where the machine is to act before another arrives. With no store to save an instance to, a full pool sheds an input for a new key and puts out no live instance for it, and an idle instance stays in its slot; `idle_ms`, `max_inbox` and `commit_delay_us` are taken and change nothing a document sees. What that form cannot serve is refused by name under the same code (`mesh/codegen-keyed-pool-unsupported`): `key_from: data.<field>`, which needs the data wire, `journal:`, `follows:` and `position_from:`, what the deployment keeps durable, an open machine in the deployment, and every part of it that wires the machine to a Mesh transport, a binding, a subscription, a listen endpoint, `partitions:` routes or a remote `<invoke type="scxml">`, since its host hands it every input. Every other backend refuses a machine with `sessions:` (`mesh/codegen-keyed-pool-unsupported`) rather than emit it as one session: the generated C++ router's pool is the `server:` block's declared instances above, and the Kotlin and Swift host cores do not carry the pool yet.
- **What a pool does not keep.** A request a session sent and still waits on is interrupted by a restore, as §10.11 says of every checkpoint; a session that waits on one is therefore not dropped while idle.
- **The receipt a pool's bindings take** (amended by ADR 0109, decision D10) is the one their deployment declares. A client whose `https` accepting binding is durable has an outbox in the pool's store, appended to by the write of each checkpoint that holds what a session sent it, and the server answers the client from it (§10.11, "On the `https` binding"; `Pool::outboxes`, `HttpsServer::keep_outboxes`). Its `mailbox` is a window the sessions share, a send past it refused at admit as §16.7 row 9; an entry older than `retain_ms` expires (`Pool::expire`), told to the host (`PoolError::OutboxExpired`) and raised in the session that sent it as row 15. A binding over the store has the store's receipt and reads no `receipt:` (below, "Bound over the store").
- **An orderly stop** (amended by ADR 0109, decision D10). `Pool::stop(deadline)` admits nothing more (what arrives is shed), runs what each inbox holds to completion, waits for a run another thread is in the middle of, and then saves every session in memory as a clean checkpoint, its endpoint taking nothing in after it, drops it and releases its lease; it answers a report of the sessions saved and of those not saved, each with its reason. It reads its deadline before each run and before each transaction, which saves many sessions, and asks the store for nothing after it but to release the leases of those it saved last; a store that is away ends its saves after one wait (amended by ADR 0248, decision D6). A session not saved by the deadline restores from its last durable checkpoint, with the `RESTORED` of §16.7 row 17, as after a crash; one saved raises nothing. The host stops its binding's server first (`HttpsServer::stop`, §22.4), so that nothing is taken in while the sessions are saved; catching the signal that asks it to stop is the host's (docs/SCE_SERVER_DEPLOY.md, section 4).
- **A session is its machine and its key** (amended by ADR 0114, decision D2). A pool keeps its sessions through a handle of the session store that keeps its machine's (`SessionStore::machine`; `SqliteStore::of_machine`, `MemoryStore::of_machine`): a session's row, its lease and the notes an expiry wrote for it are found by the machine and the key, so the machines of a deployment keep their sessions in one store and an equal key of two of them names two sessions. A handle of the empty name is the one machine of a store that keeps one, which a pool of any machine takes; a handle of another machine is refused when the pool is built (`PoolConfigError::StoreOfAnotherMachine`). What is not a session's, the journal, the outboxes and the counter of versions and fences, is one for every machine of a store.
- **The event journal** (amended by ADR 0114, decisions D1 and D4). A pool whose machine keeps a journal (`journal: true`) appends what each session says by the write of the checkpoint that holds it (§10.11, "What the write of a checkpoint carries beside it"). A pool whose machine follows journals (`follows:`) is given the store they are kept in (`KeptIn::journal`: the store the followed machines' pools write, or a handle on it), and the host calls `Pool::follow` on its schedule, as it calls `Pool::due`, and runs each key it answers. A call hands out first what was handed and lost, then reads at most `FOLLOW_PAGE` (256) entries past the last one it read, up to the store's horizon, and holds at most `FOLLOW_WINDOW` (4096) entries read and not yet taken in. Each entry of a followed journal goes to the session its record's `key_from` field names, or to the one session of a pool whose `key_from` is `none`, as an external event of the entry's event whose data is the entry's record, read by the record the build described for that kind of entry as the event of a fact the session said itself carries it; its `_event.origintype` is `sce:journal`, and its `_event.origin` is `journal://<machine>/<key>/<position>`, the key percent-encoded as one segment of a URI path (RFC 3986 section 3.3), an empty one for the one session of a machine that keeps one (`journal://<machine>//<position>`), or `journal://<stream>/<position>` for an observed stream. Each entry takes effect once:
  - a session keeps, for each journal, the position of the last entry it took in, in its checkpoint, written with what that entry did, and drops an entry at or below it as a repeat;
  - the reader hands a session the entries of its key in the order of their positions: one handed and lost (its session dropped before a durable checkpoint held it) is handed again before any later one of its key, and no later one is handed while the key's session is in another place than the earlier one went to;
  - the reader's mark, kept in the store under the machine's name (`JournalStore::keep_read`, never above the horizon), is the position through which every entry it read was taken in by a durable checkpoint; a pool that starts reads on from it (`JournalStore::read_through`), and a view rebuilt under a new name reads from position 0;
  - an entry of a key another process leases is that process's to hand: it is passed once that session's stored checkpoint holds its position, and handed here once the lease runs out.

  **An entry waits for a configuration that takes it** (amended by ADR 0243, decision D5). A document may name in `sce:takes` of a state the journals it takes there (`docs/SCE_ACCEPTED_SUBSET.md` §2.8). An entry of a journal some state names is handed to the session's machine only while its configuration holds a state that names it, and holds every later entry of that journal for the key behind it; every other input, a request or an entry of another journal, is taken past it, so that the turn that returns the configuration to such a state can come, and the run that returns hands the entry. The session's position and the reader's mark stay below an entry that waits, the session stays in memory, a pool that stops leaves the entry to the next process, and `sce_pool_held_entries` counts it (`docs/SCE_SERVER_DEPLOY.md` section 10.1). A journal no state names is taken in every configuration.

  A follower that cannot keep up stops the reader: a session's inbox at `max_inbox` holds back the later entries of its key, a pool at `max_live` stops the reading, and nothing is dropped. An entry no session can be handed (its schema no kind of entry the build described, its data no value of its record, no key read from it) is told to the host (`PoolError::Unfollowed`) and passed. A pool keyed by `client` follows nothing (`mesh/deploy-invalid-journal`), and a follower's document declares no top-level `<final>` (`mesh/codegen-journal-mismatch`): a session that ends takes its positions with it, and an entry handed again after its end would start its key's session anew and take effect twice.

- **Bound over the store** (amended by ADR 0182, decisions D1 to D8). Two keyed pools of one device whose sessions one session store keeps send to each other through it, each binding the other:

  ```yaml
  bindings:
    "#<peer>": { transport: store, window: <integer> }  # window optional, 1024
  ```

  Both ends are keyed pools of one device (a machine that is one session declares `sessions: { key_from: none }`), and each declares the binding back. A binding with an end that is no pool, a target that is no machine of the deployment or one of another device, one the other end does not declare back, or a key it does not read (`receipt:`, `retry:`, `auth:`) is refused (`mesh/deploy-invalid-store-binding`), and what a pool refuses on any binding of its own (`ordering: required`, `delivery: causal`) it refuses here. A request that waits for its reply is not carried (`mesh/topology-request-over-one-way-binding`), and its deadline, `deadline_ms:`, not taken (`mesh/deploy-deadline-on-one-way-binding`). What a session sends the peer is appended to the queue of the two machines by the write that keeps its checkpoint (§10.11, "On a store binding"); the peer's pool reads the queue in position order and hands each envelope to the session its row names, by the rules of the journal's reader above, at most `QUEUE_PAGE` (256) envelopes of a queue in one read and at most `QUEUE_WINDOW` (4096) read and not yet taken in. The session is told the envelope as sent by `mesh://<machine>/<key>` (§10.9 invariant 13), and answers it there. The envelopes one session sends one key are taken in in the order sent; nothing is promised across keys or across sending sessions, an order a statechart of the deployment keeps when it needs one. A pool reads its queues when its host calls `Pool::read_queues`, on the host's loop for what a process on the same store appended, and at once within one process: once a write that appended to a queue is durable, the receiving machine's watcher (`Queues::watch`) is called with the sending machine's name. The Rust host core serves it: a program makes one `Queues` and gives it, with the store, to each pool bound over the store (`KeptIn::queues`). `Pool::new` refuses a store whose identity is not the one the process's pools joined (`PoolConfigError::StoreNotJoined`), and a machine bound over the store that was not given its queues (`PoolConfigError::Missing`).

**Backward compatibility.** A binding without placeholders behaves exactly as before — the carrier field is a literal value resolved at build time. No `discovery:` deploy-level block is required or supported; runtime target selection is a *binding* property, not a deployment-wide mode.

**An open set of instances is no pool** (amended by ADR 0113, decisions D6 and D7). A machine with `instances: open` runs as copies no deployment lists (§10.9 invariant 11), and stands beside no `sessions:` and no `server:` block (`mesh/deploy-invalid-instances`): a pool of open machines would be several masters of one key, which the lease and fence of a keyed pool choose one of, and a `server:` block's instances are the ones it lists. A keyed pool bound to an open machine is built with the store that keeps its members, the one its sessions are kept in (`KeptIn::members`), and refused without it (`PoolConfigError::Missing`). What concerns one instance (its readiness, the store's answer for its member, the end of its membership) reaches only the sessions whose routers bind it. A session is loaded holding only the instances whose members the store still holds: one its checkpoint binds whose member ended, an end no tell reached because the session was out of memory or a stop saved it first, is unbound at the load as the end unbinds it (ADR 0113, D4 and D6, amended 2026-12-09). A session's router binds at most `max_instances` instances; at the bound a new one's envelope is shed, `503` at the `https` edge (§22.4), under either receipt, and no instance whose state is owed is put out for it.

### 14.5 Cross-transport auto-bridging — rejected

SCE Mesh does not automatically translate envelopes between transports. A machine that receives an envelope over one transport and wants to forward it over another does so through explicit SCXML transitions, with a `<send target="#other">` action whose target resolves to a binding on the second transport. This is application responsibility, not codegen.

Rationale:
1. Transport-native encoding matters (SOME/IP method_id, Zenoh KeyExpr structure, DDS topic QoS). Mechanical envelope translation erases semantics that the author may depend on.
2. Bridging logic is often application-specific (rate limit, filter, enrich). Pushing it into codegen forces a one-size-fits-all policy.
3. The explicit SCXML path makes the cross-transport hop visible in the state machine — essential for debugging and auditing.

Any future revisit would require explicit motivation in a new section; the default answer remains "write the bridge as an SCXML transition in the bridging machine".

**Principles**:

1. **No duplication with external infra**: `vsomeip.json` declares `{service: motor_control, id: 0x1001}` exactly once. deploy.yaml says `service: motor_control` and the build tool resolves.
2. **Names, not numbers**: IDs are implementation details of the transport. SCXML and deploy.yaml talk in stable logical names.
3. **Same SCXML, multiple deploy.yaml**: A single `brake.scxml` deploys to a vehicle (SOME/IP + vsomeip.json from OEM), an IntraECU bench (SHM, no external config), or an MMORPG server (Zenoh + peer config) just by swapping deploy.yaml.
4. **Strict validation**: no key is silently absorbed. Every config struct that can carry `deny_unknown_fields` does; a per-binding entry cannot, because its transport-native keys (`key:`, `topic:`, `protocol:`) arrive through a flattened catch-all map that `deny_unknown_fields` would reject wholesale. That surface is instead closed against the transport registry: the legal set is the typed schema fields plus the bound transport's `required_binding_fields` + `optional_binding_fields` (§10.4.2), and anything outside it is rejected at parse time (`mesh/deploy-unknown-binding-field`) with the legal set attached, ordered closest-first to what the author wrote. Missing names in external configs fail the build. Request/response pairing mismatch fails the build.

**Deprecated (Session E cleanup)**: inline `service_id: 0x1234` / `method_id: 0x0042` / `event_group_id` / `event_id` / `getter_id` / `setter_id` as shipped in Session C. Retained as a parse-tolerant migration path but emitting a warning; removed after all in-tree fixtures are migrated.

### 14.6 RPC responder set (`reply_from:`)

the RpcReply event must be received from a target in the request binding's **responder set**. The set is declared by the binding's `reply_from:` key and defaults to the binding's own target, which is the same-target rule. A reply carrying a live correlation id from outside the set does **not** retire the correlation entry — the request stays answerable by a declared responder — and raises `error.communication` with `reason = "RPC_REPLY_FROM_UNDECLARED_PEER"` (§16.7 row 14).

The gate exists because a correlation entry is a **one-shot resource**: whoever matches it retires it. Without the check, any peer that learned a correlation id could retire another peer's pending request, and the genuine reply would then arrive with nothing to match — the request would hang until its deadline. The check therefore runs **before** the erase, on both correlation paths (`pending_rpcs_` for `<send>` RPC, `InvokeCorrelation` for `<invoke type="sce:mesh-rpc">`).

**Cross-target pairing** (request to `#A`, reply from `#B` — broker, proxy, and fan-in topologies) is supported by declaring `#B` in `#A`'s `reply_from:`. It is gated on the transport registry's `supports_cross_target_reply` (§10.4.2): `someip` and `local` correlate through a lookup table keyed on an identifier the sender minted, so a reply landing on a different inbound path can still be matched; `zenoh_keyexpr` cannot, because `session.get` binds the reply closure to one target's KeyExpr at the protocol layer. A `reply_from:` set wider than its own target on a transport that cannot carry it is rejected at parse time (`mesh/deploy-cross-target-reply-not-supported`) rather than generating a router whose declared set can never be exercised.

```yaml
bindings:
"#alpha":
  transport: someip
  service: alpha_svc
  # #broker answers on alpha's behalf. Omit the key entirely for the
  # same-target default; the binding's own target is always a member.
  reply_from: ["#alpha", "#broker"]
```

Deploy validation rejects an empty list and any member that is not a `#<machine>` target present in the topology (`mesh/deploy-invalid-reply-from`).

### Partition resolution rules

When `partitions:` is present:

1. **Coverage**: every `<parallel>` region and every `<invoke>` in every listed machine must be covered by exactly one partition, OR be explicitly assigned to a default partition (see rule 2). Uncovered orthogonal units are a build error — the analyzer never silently places them anywhere.
2. **Default partition** (must be explicit):
   - A machine **not mentioned in any `partitions:` entry** runs single-process on its device with no split. No warning; this is the normal monolithic case.
   - A machine that IS mentioned but leaves some orthogonal units unassigned — **build error**. The analyzer prints every unassigned orthogonal unit with its path and requires the author to either assign it to an existing partition or add a dedicated `<machine>_default:` partition. There is no silent inheritance. The error diagnostic reads:
     ```
     error: machine 'brake' has partitions declared, but the following orthogonal
            units are unassigned:
              - parallel_region: brake/monitoring
              - invoke: brake/compute_force_inv
            Either add them to an existing partition under machines: [brake],
            or declare a 'brake_default' partition with contains: entries for each.
     ```
   - This explicit-everywhere rule keeps distribution topology readable: any deploy.yaml reader can recover the full state → process map by reading only `partitions:`.
3. **Distributability check**: each partition boundary is validated against the Parallel Region Distributability rule (§16.3) and Cross-Region Transition rule (§16.4). Violations fail the build in strict mode or auto-merge in permissive mode.
4. **Transport binding**: inter-partition events (between pieces of the same machine) travel over `transport_binding`. Default is `shm` if all partitions run on the same device; otherwise `custom_tcp` (Session E reference).
5. **Synthesized machines**: `<invoke type="scxml">` inline `<content>` produces machine `<parent>__sce_synth_invoke__<id>` (§9.6.6). It follows the same partition rules as named peers and may be placed in any partition. The reserved `__sce_synth_invoke__` infix is checked at build time against author-declared machine ids; a collision is a hard error. A synthesized machine's parent's partition assignment **does not** auto-propagate — the synthesized machine must be either explicitly assigned or placed in a default partition per rule 2.

6. **Uniqueness of partition names**: Partition names are globally unique across the deployment. A duplicate `partitions.<name>:` is a deploy.yaml parse error (`deny_unknown_fields` catches it on re-insert). Partition names double as process identities at runtime; uniqueness is required for log correlation and the IRP harness (§16.8) to map partitions to OS processes.

7. **Single-device per partition**: A partition occupies exactly one device (its `device:` field). A single partition cannot span multiple devices — that would require cross-device transport for the partition's internal membership, which contradicts the partition abstraction (a partition is the unit of single-process execution). Cross-device splits are expressed as multiple partitions, one per device.

8. **Unit-to-partition uniqueness**: Every orthogonal unit (parallel region, invoke) appears in **at most one** partition's `contains:` block. A unit listed in two partitions is a hard build error, citing both partition names. The analyzer emits the unit's canonical path (`<machine>/<region>` or `<machine>/<invoke_id>`) so authors can locate the collision precisely.

9. **Machine-membership consistency**: A partition's `contains:` entries must reference only machines listed in its `machines:` field. Listing `contains.parallel_regions[*].machine: X` while `machines: [Y]` is a hard build error. This prevents one partition from reaching into another's address space.

10. **Empty partitions**: A partition with `contains:` omitted or fully empty is a hard build error. Empty partitions have no runtime purpose and usually indicate a copy-paste error. Authors who want a reserved partition with no initial units must add a placeholder comment and a dummy unit (which itself must exist).

11. **Nested parallel partitioning**: Inner-region units of a nested `<parallel>` (§16.3) follow the same partition rules independently. An outer region assigned to partition `P_outer` may contain an inner region assigned to `P_inner`; the inner region then runs in `P_inner`'s process, while `P_outer` retains the outer region's non-inner-parallel states. The two partitions communicate via `transport_binding`.

12. **Parallel root partition designation**: Every distributed `<parallel>` — a `<parallel>` whose regions span two or more partitions — must have exactly one partition claiming that `<parallel>`'s root via `partitions.<name>.hosts_parallel_roots: [{machine, parallel}]`. The root partition owns the `ParallelCompletionTracker` (§16.5) and is the site where `done.state.<parallel_id>` is raised into the local external queue. A `<parallel>` whose regions live entirely in a single partition has that partition as implicit root; the field may be omitted in that case. Rule 8's unit enumeration is unchanged — a `<parallel>` container id is **not** an orthogonal unit (the container runs wherever any of its regions run); rule 12 is a layered, orthogonal obligation on top of rules 1/8. A claimant partition must co-host at least one region of the claimed parallel: the tracker aggregates local region completions plus inter-partition `ParallelRegionDone` envelopes (§16.5 wire 21), and a root that co-hosts no region would force gratuitous inter-partition traffic for its own region updates. Violations:
    - Zero claimants on a distributed `<parallel>`: `mesh/partition-parallel-root-undesignated`.
    - Two or more claimants on the same `(machine, parallel)` pair: `mesh/partition-parallel-root-ambiguous`.
    - `hosts_parallel_roots[*].machine: X` while `machines: [Y]` (rule 9 shape applied to root entries): `mesh/partition-parallel-root-not-in-machines`.
    - A claimant that co-hosts no region of the claimed parallel: `mesh/partition-parallel-root-non-host`.
    - `barrier_timeout_ms:` set on a partition with no `hosts_parallel_roots:` entries: `mesh/partition-barrier-timeout-without-root` (the timeout has no tracker to gate; §14 grammar L2731+).

    **Status (2026-04-20, rule 12 atomic bundle + §16.5 transport landed)**: the `hosts_parallel_roots:` serde field, the rule 12 validator, the §16.5 `ParallelCompletionTracker` runtime, the `tools/codegen/templates/mesh/cpp/parallel_final.jinja2` partition-aware branch body, AND the inter-partition wire-21 transport delivery have landed together in two commits (atomic trio + transport closure). The five rejection diagnostics above (`undesignated`, `ambiguous`, `not-in-machines`, `non-host`, `barrier-timeout-without-root`) each have a unit test in `sce-build/crates/emit/src/mesh/partitions.rs` and a `tests/mesh/partition_rule12{a..e}_*.yaml` integration fixture registered in the ctest matrix. The tracker primitive lives at `sce/include/mesh/ParallelCompletionTracker.h` (header-only, per-`<parallel>` threshold firing + re-entry reset + single-shot duplicate absorption); `MeshDispatch::dispatchEnvelope` routes wire-21 `ParallelRegionDone` envelopes via SFINAE-detected `engine.onParallelRegionDone(env)` into the root partition's per-parallel tracker. The `--partition <name>` CLI flag on `sce-codegen` selects the partition identity for codegen; `model.partition_parallel_roles` maps each `<parallel>` id to one of `Root | NonRoot | SinglePartition`, and `parallel_final.jinja2` branches accordingly. **Inter-partition transport** is wired through the generated `TransportRouter`: NonRoot codegen emits one outbound shm channel per unique destination partition (`/sce_p21_<src>_<dst>`, `Mode::Create`); Root codegen emits one inbound channel per source partition (same name, `Mode::Open` with lazy reopen on `pumpWire21Inbound()`). The dispatch from `parallel_final.jinja2` goes through `engine.triggerParallelRegion{Local,Remote}*` base hooks (no derived-SM downcast) — the SM ctor installs closures that terminate in `tracker_<pid>_.onLocalRegionComplete(...)` (Root) or `sendParallelRegionDone(...)` (NonRoot, which routes through `parallel_region_done_callback_` set by the router). End-to-end verification lives in `tests/mesh/test_mesh_partition_rule12_e2e.cpp`, which fork+execs two binaries built from the same `motor_partition.scxml` with `--partition motor_left` (Root) and `--partition motor_right` (NonRoot) and asserts the Root SM enters `<final id="all_done">` after the wire-21 round-trip. **Scope carve-out that intentionally does not land in this transport closure**: `transport_binding: custom_tcp` codegen — the wire-21 channel emitter currently only materializes shm (`PartitionWire21Channel = ShmChannel<>`); a `custom_tcp` partition pair on a distributed `<parallel>` route is **rejected at deploy validation time** via `mesh/partition-wire21-custom-tcp-unimplemented` (`validate_parallel_root_designation` Pass 2b), so the configuration gap surfaces at build instead of runtime. The diagnostic message guides the author to switch to `shm` (same-device deployments) or wait for the custom_tcp wire-21 emitter. **The §16.5 L3500 finite barrier-timeout runtime has since landed and is no longer a carve-out**: when a Root partition declares `barrier_timeout_ms:`, the generated SM ctor populates `ParallelCompletionTracker::TimerHooks` — the arm callback schedules `Event::Error_communication` on the base engine's `PullScheduler` under the deterministic send id `__sce_barrier_timeout_<parallel_id>`, carrying a `CommunicationError` (`ReasonCode::ParallelBarrierTimeout`, §16.7 row 6) rendered by `CommunicationError::toJsonBytes()`, and re-arms on every sub-threshold completion so the captured `missing_regions` matches tracker state; the cancel callback tears the entry down at threshold so the `done.state` raise wins the race. Absent the declaration no `TimerHooks` is emitted — the W3C normative infinite-timeout default, under which a stuck NonRoot does leave the Root tracker indefinitely incomplete. §16.5 carries the normative description and §14 the `barrier_timeout_ms:` shape. The original atomicity argument — any two-of-three landing alone creates the "built but unconsumed" or "silent selection" anti-patterns — is preserved by the single-commit landing of validator + tracker + template, and the transport closure is itself atomic (codegen + runtime + E2E in one commit). Rule 12 enforcement is now unconditional and end-to-end.

### Pattern override grammar

The `patterns:` block under each machine declares explicit pattern classification for events whose names fall outside the inference conventions (§8.1). Formally:

```
patterns ::= { event_name → pattern_override }*
pattern_override ::=
  { kind: PatternKind, paired_with?: event_name }

PatternKind ::= RpcRequest | RpcReply | FireForget
              | EventSubscribe | EventUnsubscribe | EventNotify
              | FieldRead | FieldWrite | FieldNotify
```

**Resolution**: An event's pattern is resolved in this precedence order:

1. **Inference (highest authority)**: If the event name matches a convention prefix (`service.request.*`, `service.response.*`, `event.notification.*`, `field.get.*`, `field.set.*`, `field.notify.*`, `event.subscribe.*`, `event.unsubscribe.*`), the pattern is fixed by inference. A `patterns:` entry that declares a **different** `kind:` for the same event is a hard build error (`kind override of inferred pattern`).
2. **Explicit override**: If the event name does not match any convention prefix, the `patterns:` entry's `kind:` applies. Absence of a `patterns:` entry for such an event means `kind: FireForget`.

**`paired_with` semantics**:
- **Required**: when `kind: RpcRequest` AND the event name is not `service.request.X` (i.e., the default mirror pairing cannot apply). Absence is a hard build error (`RpcRequest without paired_with outside convention`).
- **Rejected**: on any `kind:` other than `RpcRequest`. Presence is a hard build error.
- **Referent**: `paired_with` must name an event that either (a) appears in the same machine's SCXML as a `<transition event="...">` or (b) has a `patterns:` entry with `kind: RpcReply`. Unresolved referents are a hard build error (`paired_with target not found`).
- **Responder set**: the RpcReply event must be received from a target in the request binding's responder set — declared by `reply_from:`, defaulting to the binding's own target (the same-target rule). A reply from outside the set does not retire the correlation entry and raises `error.communication` with `reason = "RPC_REPLY_FROM_UNDECLARED_PEER"` (§16.7 row 14). Cross-target pairing (request to `#A`, reply from `#B`) is supported by declaring `#B` in `#A`'s `reply_from:`, gated on the transport registry's `supports_cross_target_reply`. Full grammar and rationale: §14.6.

**Overlap with inference**: if `paired_with` names an event whose own pattern is inferred as something other than `RpcReply` (e.g., `field.notify.X` which infers as `FieldNotify`), the build fails with `paired_with target has incompatible inferred kind`. The author must either rename the reply event to match the `service.response.*` mirror or declare both via `patterns:` entries that are consistent.

**Worked example**: an author models a request/response where the reply event carries a value-oriented name:

```yaml
patterns:
  "service.request.compute_force":
    # inferred: RpcRequest. paired_with required because mirror name doesn't match.
    paired_with: "force.computed"
  "force.computed":
    kind: RpcReply         # explicit: not inferrable from the name
```

### Codec schema gate

`codec:` selects the payload serialization (envelope framing is always CBOR per §13). Allowed values: `json` (default), `cbor`, `typed`, `raw`.

- `json`, `cbor`, `raw`: payload is opaque bytes to sce-build; no schema required.
- `typed`: payload is a compact binary encoding generated by sce-build from an event schema. **Schema declaration is REQUIRED.**

**Rule**: When a binding declares `codec: typed`, every event sent or received on that binding MUST have a schema declared under `events.yaml:<event_name>.schema`. Absence is a hard build error (`TopologyError::TypedCodecMissingSchema`). This prevents silent codec fallback — a missing schema would otherwise force sce-build to degrade to JSON, producing a codec tag mismatch between the two endpoints.

The rule is applied per-event, not per-binding: a binding may carry a mix of events where only some use the typed codec (via per-event override — future capability); the typed events must all have schemas, the others may omit them.

### Example: IRP distributed conformance harness

```yaml
version: "1.0"

topology:
  harness_host:
    platform: linux
    target: x86_64
    transports:
      custom_tcp:
        listen: "127.0.0.1:0"     # ephemeral port; harness assigns
    machines:
      test487:
        source: tests/w3c/test487.scxml
      test487__sce_synth_invoke__subtask:   # synthesized from inline <content>
        source: <auto>            # extracted at build time

partitions:
  test487_main:
    device: harness_host
    machines: [test487]
    contains:
      parallel_regions:
        - { machine: test487, region: watchdog }
  test487_worker:
    device: harness_host
    machines: [test487]
    contains:
      parallel_regions:
        - { machine: test487, region: executor }
      invokes:
        - { machine: test487, invoke: subtask }
```

The harness spawns `test487_main` and `test487_worker` as separate OS processes on `harness_host`, wires them via `custom_tcp`, and runs the standard W3C IRP verification against the combined system.

### Example: Automotive

```yaml
version: "1.0"

topology:
  brake_ecu:
    platform: qnx
    target: aarch64
    transports:
      someip:
        config: ./config/brake_ecu/vsomeip.json   # OEM-supplied
        application_name: brake_app
    machines:
      brake:
        source: brake.scxml
        bindings:
          "#motor":
            transport: someip
            service: motor_control                 # resolves to service_id/instance_id via vsomeip.json
            events:
              service.request.apply_force:
                method: apply_force                # resolves to method_id
              event.notification.motor_status:
                event_group: status_group          # resolves to event_group_id + event_id
            qos:
              protocol: TCP                        # SOME/IP native: TCP for reliable
          "#dashboard":
            transport: can
            address: "can0:0x100"
            signals: "vehicle.dbc"                 # CAN native: DBC signal layout
        subscriptions:
          - event: event.notification.vehicle_speed
            source: "#chassis"

  motor_ecu:
    platform: qnx
    target: aarch64
    transports:
      someip:
        config: ./config/motor_ecu/vsomeip.json
        application_name: motor_app
    machines:
      motor:
        source: motor.scxml
        bindings:
          "#brake":
            transport: someip
            service: brake_control

  dashboard_ecu:
    platform: linux
    target: aarch64
    machines:
      dashboard:
        source: dashboard.scxml
        bindings:
          "#brake": { transport: can, address: "can0:0x101" }
          "#cloud":
            transport: grpc
            address: "telemetry.oem.com:443"
            tls: true                              # gRPC native: TLS config

discovery:
  mode: static
```

SOME/IP application routing (`application_name`, routing manager, security) comes from the referenced `vsomeip.json`. `sce-build` never re-declares it.

### Example: MMORPG

```yaml
version: "1.0"

topology:
  zone_server_1:
    platform: linux
    target: x86_64
    machines: [npc_ai, quest_tracker, loot_system]

  zone_server_2:
    platform: linux
    target: x86_64
    machines: [boss_ai, raid_controller]

  gateway:
    platform: linux
    target: x86_64
    machines: [session_manager, matchmaker]

transport:
  default: udp
  overrides:
    "* -> gateway": grpc

discovery:
  mode: dynamic
  resolution:
    strategy: priority
    priority_order: [local, udp, grpc]

qos:
  defaults:
    qos: best-effort
    priority: normal
```

---

## 15. Zenoh Transport Template Specification

Zenoh is a primary Phase 3 transport target. This section defines the `zenoh_transport` codegen template — how deploy.yaml Zenoh configuration maps to generated code that calls zenoh-c/zenoh-pico APIs directly.

### 15.1 Key Expression Mapping

SCXML `#id` targets are mapped to Zenoh key expressions via `deploy.yaml`. SCXML documents never contain Zenoh key expressions — location transparency is preserved.

```yaml
# deploy.yaml
topology:
  brake_ecu:
    machines:
      brake:
        bindings:
          "#motor":
            transport: zenoh_keyexpr
            key: "vehicle/powertrain/motor/cmd"
          "#dashboard":
            transport: zenoh_keyexpr
            key: "vehicle/body/dashboard/status"
```

#### Key Expression Structure

```
Convention: {domain}/{subsystem}/{machine}/{direction}

Examples:
  vehicle/powertrain/motor/cmd        # commands to motor
  vehicle/powertrain/motor/status     # status from motor
  vehicle/body/dashboard/events       # events to dashboard
  vehicle/chassis/brake/cmd           # commands to brake
```

#### Subscribe Patterns

The receiving side uses Zenoh wildcard subscriptions generated at build time:

```
brake.scxml receives events from any source:
  subscribe("vehicle/chassis/brake/cmd")

motor.scxml receives from brake and dashboard:
  subscribe("vehicle/powertrain/motor/cmd")

monitoring tool subscribes to everything:
  subscribe("vehicle/**")
```

The build tool generates subscribe patterns from the topology map — if machine A sends to machine B, B's subscribe pattern includes A's publish key.

### 15.2 Session Management

A single Zenoh session is shared across all state machine instances on the same device. The `zenoh_transport` template generates an `init_zenoh_session()` function that creates one session, and all per-target send functions share it:

```
Generated code (per device):
    |
    +-- init_zenoh_session()  (one session per device)
        |
        +-- send_to_motor()   (uses shared session)
        +-- send_to_dashboard() (uses shared session)
        +-- subscribe_brake()  (uses shared session)
```

```cpp
// [generated] zenoh session initialization
static z_owned_session_t session_;

void init_zenoh_session() {
    z_config_t config = z_config_default();
    // deploy.yaml zenoh config applied here
    z_config_insert(config, Z_CONFIG_MODE_KEY, "peer");
    z_config_insert(config, Z_CONFIG_CONNECT_KEY, "tcp/192.168.1.1:7447");
    session_ = z_open(z_move(config));
}

// All send functions use the shared session
void send_to_motor(const EventDescriptor& event) {
    z_put(z_loan(session_), motor_key_, payload, len, &opts);
}
```

Rationale: Zenoh sessions manage peer discovery, connection pooling, and resource allocation. Multiple sessions on the same device waste resources and can cause discovery conflicts.

### 15.3 QoS Configuration (deploy.yaml → Generated Code)

Zenoh QoS is configured in deploy.yaml using Zenoh-native terminology. The `zenoh_transport` template generates code that applies these settings directly:

```yaml
# deploy.yaml — Zenoh-native QoS, not abstracted
bindings:
  "#motor":
    transport: zenoh_keyexpr
    key: "vehicle/powertrain/motor/cmd"
    qos:
      reliability: reliable           # Zenoh native: Reliable / BestEffort
      congestion_control: block       # Zenoh native: Block / Drop
      priority: real_time             # Zenoh native: 1-7 priority levels
      express: true                   # Zenoh native: skip batching
```

Generated code applies Zenoh QoS natively:

```cpp
// [generated] — Zenoh API called directly, all QoS preserved
void send_to_motor(const EventDescriptor& event) {
    z_put_options_t opts;
    z_put_options_default(&opts);
    opts.congestion_control = Z_CONGESTION_CONTROL_BLOCK;
    opts.priority = Z_PRIORITY_REAL_TIME;
    opts.express = true;
    z_put(session_, z_keyexpr("vehicle/powertrain/motor/cmd"),
          payload, payload_len, &opts);
}
```

**QoS is deploy.yaml-only** (see §5, Session E path B). SCXML carries no QoS annotation. The deploy.yaml binding's QoS block is the sole source for code generation.

#### Deadline Enforcement

Zenoh does not natively support delivery deadlines. For `<invoke type="sce:mesh-rpc">`, the deadline comes from `<param name="_mesh_deadline_ms">` and is enforced in generated code:

```cpp
// [generated] — deadline enforcement from <invoke> _mesh_deadline_ms param
void send_invoke_with_deadline(const Envelope& env, uint64_t deadline_ms) {
    auto timer = start_deadline_timer(std::chrono::milliseconds(deadline_ms));
    z_put(session_, motor_key_, env_bytes, len, &opts);
    if (timer.expired()) {
        inject_error_invoke(env.invoke_id, RpcStatus::DeadlineExceeded);
    }
}
```

For FireForget `<send>` without `<invoke>`, no deadline enforcement applies — the transport-native reliability setting in deploy.yaml governs retry/drop semantics.

### 15.4 Deployment Topology

Zenoh supports three modes with different trade-offs:

| Mode | Topology | Latency | Use Case |
|------|----------|---------|----------|
| `peer` | Direct peer-to-peer | Lowest | ECU-to-ECU on same network |
| `client` | Connect to router | Medium | ECU-to-cloud via gateway |
| `router` | Accept connections | N/A (relay) | Central gateway, bridge node |

#### Automotive Deployment

```
Typical vehicle network:

[Brake ECU]---+
  (peer)      |
[Motor ECU]---+--- Vehicle Ethernet ---+--- [Gateway ECU] --- Cloud
  (peer)      |                        |     (router+client)
[Body ECU]----+                        |
  (peer)                               |
                                       +--- [Diagnostic Tool]
                                              (client)

Intra-vehicle: peer mode (direct, lowest latency)
Vehicle-to-cloud: gateway acts as Zenoh router + cloud client
Diagnostics: client mode connecting to gateway router
```

#### deploy.yaml Zenoh Configuration

```yaml
zenoh_keyexpr:
  mode: peer | client | router
  connect: ["tcp/192.168.1.1:7447"]     # router endpoints (client/peer mode)
  listen: ["tcp/0.0.0.0:7447"]          # listen endpoints (router mode)
  shmem: true                           # enable Zenoh shared memory
  key_prefix: "vehicle"                 # prepended to all key expressions
  transport:
    unicast:
      max_links: 4                      # max concurrent links
    multicast:
      enabled: true                     # peer discovery via multicast
```

### 15.5 Zenoh SHM and `shm_transport` Template Relationship

Zenoh has built-in shared memory support for same-host communication. This overlaps with Phase 2's `shm_transport` template.

**Rule**: when deploy.yaml specifies `transport: zenoh_keyexpr` for a same-host binding, the `zenoh_transport` template generates code that uses Zenoh SHM automatically. Do not use `transport: shm` and `transport: zenoh_keyexpr` for the same target.

| Scenario | deploy.yaml transport | Generated code uses |
|----------|----------------------|---------------------|
| Same process | `local` | Direct function call (inlined) |
| Same ECU, no Zenoh | `shm` | POSIX shared memory ring buffer |
| Same ECU, Zenoh enabled | `zenoh_keyexpr` | Zenoh SHM (automatic, same API) |
| Cross ECU | `zenoh_keyexpr` | Zenoh network |

Zenoh SHM is transparent — the generated `z_put()` / `z_subscriber()` calls work identically whether the subscriber is on the same host (SHM) or remote (network). The `zenoh_transport` template generates the same code either way; only the deploy.yaml Zenoh session config enables SHM:

```yaml
# deploy.yaml — same ECU processes use Zenoh SHM automatically
zenoh_keyexpr:
  shmem: true    # Zenoh detects same-host subscribers and uses SHM
```

This eliminates the need for routing logic to choose between SHM and network paths — Zenoh handles it internally at the protocol level.

### 15.6 SCXML Concept → Zenoh Primitive Mapping

| SCXML Concept | Zenoh Primitive | Details |
|--------------|----------------|---------|
| `<send>` (fire-and-forget) | `session.put(key, payload)` | One-shot publish |
| `<send>` + response wait | `session.get(key, payload)` | Query/reply |
| `<invoke>` create child | `session.put(key/invoke/create, {session_id, params})` | Pub to invoke topic |
| `<invoke>` child events | `session.put(key/{session_id}/events, event)` | Child publishes on session key |
| `<invoke>` parent receives | `subscriber(key/{session_id}/events)` | Parent subscribes to session |
| `done.invoke` | `session.put(key/{session_id}/done, data)` | Child publishes final event |
| `<cancel>` invoke | `session.put(key/{session_id}/cancel)` | Parent sends cancel |
| Event receive | `subscriber(key/cmd)` | Persistent subscription |
| `error.communication` | Subscriber disconnect callback | Zenoh detects peer loss |

#### Invoke Session Key Pattern

```
Invoke lifecycle over Zenoh keys:

Parent (brake) invokes child (motor_control):

1. Parent publishes:
   vehicle/powertrain/motor/invoke/create
   payload: { session: "brake_ecu:brake:1", src: "motor_control.scxml", params: {...} }

2. Child subscribes (auto-generated):
   vehicle/powertrain/motor/invoke/brake_ecu:brake:1/cmd

3. Child publishes events:
   vehicle/chassis/brake/invoke/brake_ecu:brake:1/events

4. Parent subscribes (auto-generated):
   vehicle/chassis/brake/invoke/brake_ecu:brake:1/events

5. Child reaches <final>:
   vehicle/chassis/brake/invoke/brake_ecu:brake:1/done

6. Parent cancels:
   vehicle/powertrain/motor/invoke/brake_ecu:brake:1/cancel
```

### 15.7 Build Dependencies

| Target | Zenoh Library | Notes |
|--------|--------------|-------|
| Linux x86_64 | `zenoh-c` or `zenoh-cpp` | Full feature set |
| QNX aarch64 | `zenoh-c` | Cross-compile, no Rust runtime needed |
| AUTOSAR Classic | `zenoh-pico` | Pure C, no allocator required, no_std |
| AUTOSAR Adaptive | `zenoh-c` | POSIX-compatible |

CMake integration — generated code links directly against zenoh-c:

```cmake
# When deploy.yaml uses transport: zenoh_keyexpr, generated code requires zenoh-c
# User's CMakeLists.txt links the generated target against zenoh:
find_package(zenohc REQUIRED)
target_link_libraries(brake_app
    PRIVATE SCE::Generated::brake    # generated transport code
    PRIVATE zenohc::lib              # user provides zenoh library
)

# For resource-constrained targets:
# deploy.yaml: zenoh: { implementation: pico }
# Generated code calls zenoh-pico API instead of zenoh-c
```

### 15.8 Example: Complete Automotive deploy.yaml with Zenoh

```yaml
version: "1.0"

topology:
  brake_ecu:
    platform: qnx
    target: aarch64
    machines:
      brake:
        bindings:
          "#motor":     { transport: zenoh_keyexpr, key: "vehicle/powertrain/motor/cmd" }
          "#dashboard": { transport: zenoh_keyexpr, key: "vehicle/body/dashboard/cmd" }
          "#cloud":     { transport: zenoh_keyexpr, key: "cloud/telemetry/brake" }

  motor_ecu:
    platform: qnx
    target: aarch64
    machines:
      motor:
        bindings:
          "#brake":     { transport: zenoh_keyexpr, key: "vehicle/chassis/brake/cmd" }
          "#dashboard": { transport: zenoh_keyexpr, key: "vehicle/body/dashboard/cmd" }

  dashboard_ecu:
    platform: linux
    target: aarch64
    machines:
      dashboard:
        bindings:
          "#brake": { transport: zenoh_keyexpr, key: "vehicle/chassis/brake/cmd" }
          "#motor": { transport: zenoh_keyexpr, key: "vehicle/powertrain/motor/cmd" }

  gateway:
    platform: linux
    target: x86_64
    machines:
      telemetry_bridge:
        bindings:
          "#cloud_analytics": { transport: grpc, address: "analytics.oem.com:443" }

events: events.yaml

zenoh_keyexpr:
  key_prefix: "vehicle"
  shmem: true
  transport:
    unicast:
      max_links: 8

# Per-device Zenoh mode overrides
zenoh_overrides:
  brake_ecu:
    mode: peer
  motor_ecu:
    mode: peer
  dashboard_ecu:
    mode: peer
  gateway:
    mode: router
    listen: ["tcp/0.0.0.0:7447"]
    connect: ["tcp/cloud-gateway.oem.com:7447"]

discovery:
  mode: static

qos:
  defaults:
    qos: reliable
    deadline: 10ms
    priority: high
```

---

## 16. Distributed W3C SCXML Conformance

This section is the formal conformance statement for distributed execution of W3C SCXML 1.0 under SCE Mesh. It defines what "distributed conformance" means, which constructs are distributable, how partition boundaries are validated, and how the W3C IRP test suite is leveraged as empirical proof.

### 16.1 Conformance claim

**Claim**: SCE Mesh executes a W3C SCXML 1.0 document distributed across multiple OS processes (and optionally multiple devices) such that, for every document and every deployment satisfying the Distributability Rules (§16.3, §16.4, §16.5), the observable behavior is **distributed-equivalent** (§16.2) to single-process execution of the same document.

**Scope of conformance**:
- All W3C SCXML 1.0 normative constructs: `<state>`, `<parallel>`, `<final>`, `<history>`, `<transition>`, `<onentry>`/`<onexit>`, `<raise>`, `<send>`, `<invoke>` (type=`scxml`), `<cancel>`, `<if>`/`<elseif>`/`<else>`, `<foreach>`, `<log>`, `<assign>`, `<datamodel>`/`<data>`, `<donedata>`, `<script>`, `<finalize>`, `<content>`, `<param>`, `<namelist>`.
- All executable content semantics including `<finalize>`, `autoforward`, `<send delay>`, `<cancel>`, internal/external event queue ordering.
- `_event` standard fields including `origin`, `origintype`, `sendid`, `invokeid`, `data`, `type`.
- Error events: `error.execution`, `error.communication` per the W3C error-naming convention.

**Scope exclusions** (explicitly not claimed):
- Cross-machine macrostep atomicity. W3C §3.12 requires atomicity only within a single session; SCE Mesh respects this per-session. Cross-session observable ordering is defined by §10.1 (per-sender FIFO) and §16.2 (distributed equivalence), not by macrostep atomicity.
- Strong real-time ordering guarantees that a physical transport cannot supply (e.g., synchronized wall-clock delivery across continents). Conformance is observational, not chronometric.
- Execution under transports marked `conformance: degraded` (§10.4). Authors opting into degraded transports accept reduced conformance.

### 16.2 Distributed equivalence (weak)

The observational equivalence relation used for conformance is **weak equivalence**, defined below. Strong equivalence (all interleavings match single-process) is not claimed because it is provably unachievable without a global coordinator, which would eliminate the performance benefit of distribution.

**Weak distributed equivalence** between a distributed execution `E_d` and a single-process reference execution `E_s` of the same document D holds iff:

1. **Final configuration match**: if `E_s` reaches a stable configuration `C_s` (all active states; no more transitions enabled), then `E_d` reaches a configuration `C_d` whose set of active states (projected across all partitions) equals `C_s`.
2. **Done-state match**: if `E_s` terminates by reaching `<final>` at the session root with donedata `D_s`, then `E_d` terminates with the same final state and equivalent donedata.
3. **Per-sender causality**: for any two events `e1`, `e2` emitted by the same sender session in `E_s` with `e1` before `e2`, if both are observed in `E_d`, `e1` is observed before `e2` by every receiver.
4. **Invoke lifecycle match**: for every `<invoke id="X">` in `E_s` that reaches its child's `<final>`, the corresponding `done.invoke.X` is raised in `E_d` at the same invoking state (or later, but before invoking-state exit).
5. **Error event preservation**: every `error.execution` raised in `E_s` due to a document-level fault is raised in `E_d`. Additional `error.communication` events raised in `E_d` due to transport faults are permitted and not a conformance violation.
6. **External output equivalence**: for any external observer (`<log>` outputs, `<send target>` to non-mesh endpoints, `sce:output-to-file` or equivalent testing output), the multiset of outputs in `E_d` equals that in `E_s`. Total ordering of outputs across sessions is not required; per-session order is preserved.

These six properties are collectively sufficient to verify W3C IRP test outcomes: every IRP test verdict is a function of final configuration, donedata, and `<log>` outputs — all covered.

### 16.3 Parallel region distributability rule

W3C §3.4 defines `<parallel>` as concurrent orthogonal regions sharing the enclosing session's datamodel. Single-process RTC (§3.12) provides sequential consistency implicitly; distribution must reconstruct this contract without cross-process locks.

**Rule**: A `<parallel>` element's child regions may be placed in separate partitions iff **all** of the following hold. When a violation is detected, `sce-build` either fails the build with a specific diagnostic (strict mode) or auto-merges the offending regions into one partition (permissive mode, default).

**(R1) No shared writable data**. For every `<data>` declared in an ancestor scope of the `<parallel>`:
- at most one child region (including its descendants) may contain an `<assign location>`, a `<data expr=...>` initializer that depends on the data, or a `<script>` that assigns to it.
- If two or more regions perform writes to the same ancestor data, those regions must share a partition.

Exception: region-local `<datamodel>` declared inside a region is not ancestor scope from the sibling region's perspective — sibling regions cannot reach it syntactically, so no coordination is needed.

**(R2) No cross-region transitions**. A `<transition target>` must not resolve to a state inside a sibling region. A cross-region transition, when fired, exits and re-enters states across the parallel boundary; preserving the W3C exit-set/enter-set computation across processes requires macrostep atomicity, which distribution cannot supply.

Exception: a transition whose target is the `<parallel>` itself or any of its ancestors is NOT cross-region — it exits the parallel wholesale, which is local to each region (each region exits itself and the combined effect is well-defined).

**(R3) Shared reads are snapshot-scoped**. A region may read an ancestor-scope `<data>` that another region does not write (within the lifetime of the parallel activation). The value is **snapshot-captured** at parallel entry and frozen for each region partition's runtime. If the value is written by the parent outside the parallel scope, re-entries see the new snapshot.

**(R4) Script opacity**. Any `<script>` body that the static analyzer cannot prove side-effect-safe is treated as "writes every ancestor-scope data name observed in the script's lexical context". This is the conservative default. A `sce:script-safe="true"` attribute on `<script>` opts out of the conservative assumption (author promises no ancestor-scope writes); misuse is a documented risk.

**Analyzer implementation** (build-time, in `sce-build`):
```
for each <parallel> P in every machine M:
  for each child region R of P:
    writes_R = all locations written by R ∪ descendants
    reads_R  = all locations read by R ∪ descendants
    targets_R = all transition targets resolving outside R (but inside a sibling)
  for each data location L in ancestor-scope(P):
    writers = { R : L ∈ writes_R }
    if |writers| ≥ 2:
      emit constraint "regions {writers} must share a partition (R1)"
    elif |writers| = 1 and L ∈ reads_R' for R' ≠ writers[0]:
      emit constraint "region {R'} snapshot-reads L; entry-point sync required"
  for each R with targets_R ≠ ∅:
    target_regions = { sibling R'' containing a target in targets_R }
    emit constraint "regions {R, target_regions} must share a partition (R2)"
```

Emitted constraints are matched against `deploy.yaml partitions:`. If a constraint-group is split across partitions:
- **Strict mode** (`distributability: strict` in deploy.yaml): build fails with a diagnostic naming the regions and the offending data/target.
- **Permissive mode** (default): the named regions are silently merged into a single partition (the one with the lowest sort-ordered name). A build-log notice is emitted.

**Nested `<parallel>`**: R1-R4 apply at every `<parallel>` element independently. An inner parallel's regions are analysed against inner `<data>` scope AND all ancestor scopes including the outer parallel's regions. The analyzer walks `<parallel>` elements depth-first; inner violations can force outer-region merges (e.g., an inner region writes ancestor data → its enclosing outer region must share a partition with any sibling outer region that writes the same data).

**`<invoke>` as a distribution axis**: Each `<invoke>` in a machine is a distinct orthogonal unit under §14 — it may be assigned to its own partition. `<invoke>` inside a `<parallel>` region is analysed twice: (1) as an invoke unit in §14 partition coverage, (2) under R1/R2 only for the writes the invoke performs on the parent's datamodel via `<finalize>` (§9.6.4). An invoke whose `<finalize>` writes an ancestor-scope data location counts as a writer for R1 purposes, contributed to the partition hosting the invoking state.

**`<data>` initialization ordering**: R1 applies to the **lifetime** of the parallel activation — initializer writes at parallel entry count as writes for R1 purposes. A `<data>` initialized from an ancestor-scope expression inside one region (e.g., `<data id="local" expr="shared + 1"/>`) is treated as a **read** of `shared`, subject to R3 snapshot semantics.

**Status**: §14 partition schema (rules 6-10, parse-time) and §14 cross-reference rules 1/2/5/11 (coverage / default-discipline / synth-infix / nested-parallel) landed in `sce-build`. The R1/R2/R3/R4 distributability analyzer described above (shared-write detection, cross-region transition detection, snapshot-scope reads, script opacity) is **implemented** in `sce-build/crates/emit/src/mesh/distributability.rs` and runs automatically inside [`mesh::resolve_deploy_config`] (the shared entry point for `inject_partition_context_for` and `compile_mesh_transport`). Behaviour: R1 (shared ancestor-data writes) and R2 (cross-region transition targets) produce merge constraints; R3 snapshot-reads emit advisory notices without blocking the build; R4 script opacity is conservative — any ancestor-scope data identifier appearing as a word-bounded token in a `<script>` body is treated as a write. The `sce:script-safe="true"` opt-out from §16.3 R4 is not parsed yet; its absence means authors who hit a false positive must restructure the script until a consumer opens that opt-out. The `distributability: strict | permissive` knob is parsed on [`deploy::DeployConfig`] with `permissive` as the default; strict converts any R1/R2 constraint into a [`DeployError::DistributabilityR1SharedWrite`] / [`DistributabilityR2CrossRegionTransition`] and halts the build, while permissive feeds the §16.4 auto-merge fixed-point.

### 16.4 Cross-region transition auto-merge

When (R2) is violated under permissive mode (the default), the two or more regions transitively connected by cross-region transitions are merged into one partition:

```
violation: regionA has <transition target="regionB.sub">
  → merge(regionA, regionB)
  → if regionB was in partition P_B but regionA in P_A:
      P_A absorbs regionB; P_B loses regionB. If P_B becomes empty,
      P_B is dropped and its device allocation returned to pool.
```

Repeat until fixed point. Result is a **minimum-merge partition plan** that satisfies distributability while honoring as much of the author's partition request as possible.

**Status**: implemented in `sce-build/crates/emit/src/mesh/distributability.rs` as a fixed-point loop. Each R1/R2 constraint lists the regions that must share a partition; the resolver selects the lowest sort-ordered partition among the involved ones as the canonical survivor, absorbs the rest, and repeats until a full pass produces no merges. BTreeMap iteration order over partition names yields a deterministic result regardless of constraint discovery order. Each merge event records a [`distributability::MergeNotice`] on the returned plan; CLI tooling surfaces them via the `merge_notices()` accessor on [`ResolvedDeployConfig`].

**Region-partition liveness scope**. `error.communication` with `reason="PEER_PARTITIONED"` (§16.7 row 8) carries a `target: string` that is a **deploy.yaml machine identity** — the same axis the `sce/live/<machine_name>` liveliness keyexpr keys on (§10.9 invariant 4). Under multi-instance (§14.4 server pool), the machine is reported alive while any session is up. **Region partition** — an intra-machine split of `<parallel>` regions across separate OS processes — is an orthogonal axis: a region's hosting process dying does not surface as `PEER_PARTITIONED` (the machine-identity axis), so a dedicated §16.7 row 13 reason code `REGION_PARTITIONED` raises it with `_event.data = {machine, partition, last_seen_ms_ago?}`. The `PARALLEL_BARRIER_TIMEOUT` fallback (§16.5) remains available for authors who set `barrier_timeout_ms:` but fires only after the author-configured timer expires; row 13 raises as soon as the transport layer observes the partition's liveliness token drop. Transport wiring: **Zenoh per-partition liveliness tokens** under the `sce/live/<machine>/<partition>` key subspace — emitted by every partition binary whose machine declares `liveliness:` in deploy.yaml, subscribed by every sibling partition. The machine-level `sce/live/<machine>` token (row 8 axis) and the partition-level tokens coexist on the same subscriber; segment-count parsing disambiguates which reason code to raise. A machine declaring `liveliness:` must carry a `<transition event="error.communication">` handler in its SCXML; codegen otherwise rejects the build (`feedback_silently_broken_hooks` — see [`sce-build/crates/emit/src/generator.rs::reject_liveliness_without_handler`]). The gate is symmetric for row 8 (`PEER_PARTITIONED`, machine-level) and row 13 (`REGION_PARTITIONED`, partition-level) since both raises flow through `error.communication`.

**Transport-compat gate**. The liveliness emit branch fires per-transport — Zenoh on `"zenoh_keyexpr"` in the machine's transport set, SOME/IP on the F.X-3 codegen-derived `someip_liveness_service_id_self_hex` (row 13 region-liveness, RFC F.X-3) and the F.X-4 codegen-derived `someip_machine_liveness_service_id_self_hex` (row 8 machine-liveness, RFC F.X-4). Declaring `liveliness:` on a machine that supports neither path would pass the handler-presence gate yet produce zero transport-layer observer code — the required `error.communication` handler would compile but never fire, matching the `feedback_silently_broken_hooks` anti-pattern exactly. [`sce-build/crates/emit/src/mesh/deploy.rs::validate_liveliness`] therefore rejects any machine that declares `liveliness:` without one of:

1. **`transport: zenoh_keyexpr` binding or server** (any partition shape) — Zenoh emits row 8 + row 13 from a single subscriber via `sce/live/**` segment-count discrimination.
2. **`transport: someip` binding/server** (any partition shape, RFC F.X-4) — every SOMEIP `liveliness:` opt-in implicitly enables row 8 machine-level emission (vsomeip `register_availability_handler` on the F.X-4 machine-level service ID in `[0x8280, 0x82FF]`, codegen-emitted from the consolidated SCE app on every partition binary so multi-partition machines stay alive while any partition's SCE app is offering, per §10.9 invariant 4). Row 13 region-liveness additionally fires when the machine appears across ≥2 sibling partitions of the `partitions:` block (RFC F.X-3); single-partition machines have row 8 coverage but not row 13 (vsomeip's `(service, instance)` keying admits no sibling-partition observer for a machine that has no siblings).

After F.X-4 every `error.communication` row in §16.7 is transport-portable across Zenoh + SOMEIP. The previously transport-conditional row 8 (§16.7) is now uniformly observable; the row-13 ≥2-partition condition is a row-13 emission-shape constraint, not a row-8 deferral.

### 16.5 Parallel `<final>` barrier

W3C §3.7: when every child region of a `<parallel>` reaches `<final>`, the enclosing session raises `done.state.<PARALLEL_ID>` with optional donedata. Distribution requires a **convergence barrier** across partitions:

1. The **root partition** for each `<parallel>` is designated at deploy time via `partitions.<name>.hosts_parallel_roots: [{machine, parallel}]` (§14 rule 12) and owns a `ParallelCompletionTracker` for that `<parallel>`. A `<parallel>` whose regions live entirely in a single partition has that partition as implicit root; a `<parallel>` whose regions span two or more partitions requires exactly one explicit claimant. One partition may claim multiple parallels' roots (collapsing tracker ownership into a single per-machine process) or different partitions may each claim a subset of parallels (distributing tracker ownership) — rule 12 constrains per-`<parallel>` uniqueness of claimants, not per-machine cardinality of root-hosting partitions.
2. **Emission timing**: when the region's `<final>` `<onentry>` executable content completes — i.e., after the final microstep of the macrostep that transitioned into `<final>`, and **before** the region's scheduler yields control — the region partition emits a `ParallelRegionDone` control envelope (wire value 21, dedicated pattern — **not** an overload of another wire value) with:
   - `parallel_id` (CBOR key 16) and `region_id` (CBOR key 17) — typed string fields; senders MUST set BOTH on every wire-21 envelope, receivers silently drop any envelope missing either field (sender contract violation). Dispatcher routes on `pattern` + typed `parallel_id`, not on string-concat parsing of `subject`.
   - `data` = donedata payload computed from the region's `<final>` `<donedata>` (absent if none declared)
   Emission is single-shot per region activation: once a region has emitted, further microsteps within that activation do not re-emit. Re-entry of the parallel (via history or new enter-set computation) resets the tracker and starts a fresh activation.
3. The root partition's tracker records the completion. When all regions of `<parallel_id>` have reported, the root partition raises `done.state.<PARALLEL_ID>` into its **own external queue** at its current macrostep boundary, so W3C §3.7 ordering (done.state raised at the next stable configuration after the final region completes) is preserved from the root's perspective.
4. **Barrier timeout**: a configurable timer arms at the **first region completion** (local or remote) and re-arms on every subsequent completion before threshold — each re-arm captures a fresh `missing_regions` set so the eventual `_event.data` matches the tracker's state at fire time. If not all regions report before the timer expires, the root raises `error.communication` with `reason="PARALLEL_BARRIER_TIMEOUT"` and `_event.data` carrying `{parallel_id, missing_regions: [string], timeout_ms}` (§16.7 row 6). Timeout defaults to **infinity** (W3C normative — parallel final waits indefinitely); finite values are configured per-partition via deploy.yaml `partitions.<name>.barrier_timeout_ms` (§14).

**Runtime plumbing** (C++-only, §16.5 L3500):
- `deploy.yaml → PartitionDecl.barrier_timeout_ms → SCXMLModel.partition_barrier_timeouts[parallel_id] → state_machine.jinja2 Root branch → ParallelCompletionTracker::TimerHooks`. A Root partition with `barrier_timeout_ms:` set emits an `arm` / `cancel` / `on_timeout` closure triple that routes through the base engine's `PullScheduler`: `arm` calls `this->scheduleEvent(Event::Error_communication, …, "__sce_barrier_timeout_<pid>", json_bytes)`; `cancel` calls `this->cancelEvent("__sce_barrier_timeout_<pid>")`. The deterministic per-parallel send-id keeps cancel idempotent.
- **Observability gate**: a Root partition with `barrier_timeout_ms:` set whose SCXML has no `<transition event="error.communication">` is rejected at codegen (`sce-build/crates/emit/src/generator.rs::reject_barrier_timeout_without_handler`) — a set knob with no author-visible raise path is the silent-broken anti-pattern `feedback_silently_broken_hooks` forbids. The repair is to add the handler (optionally guarded on `_event.data.reason == 'PARALLEL_BARRIER_TIMEOUT'`) or to drop `barrier_timeout_ms:` from the partition declaration.
- **Scheduler pump**: the fire path relies on the base engine's `PullScheduler`, which is pulled by `tick()` — **not** `step()` alone. The `tick()` short-circuit is gated on `isInFinalState()` (top-level `<final>` only; parent-presence check on `currentState_`), so a Root partition holding a `<parallel>` whose local region has reached a regional `<final>` while sibling regions are still pending continues to pump — which is exactly the window the §16.5 barrier timer needs. The structural "is this state a `<final>` element" question stays on the generated policy as `StatePolicy::isFinalState` and is never used as a "machine is done" guard. `pumpScheduledEvents()` remains public as a fine-grained drain helper (harnesses that interleave scheduler-only pulses with explicit `step()` sequencing), but normal polling loops should call `tick()` alone.

**Cancel propagation on barrier timeout — author responsibility**. Barrier timeout raises `error.communication` on the root partition's queue and does **not** propagate a cancel signal to region partitions. Slow-but-alive regions continue executing their microsteps; cleanup of in-flight region work is the author's responsibility via standard SCXML state-leave semantics — typically `<transition event="error.communication" target="parallel_abort"/>` on an ancestor state that exits the `<parallel>`. This is load-bearing for §16.2 weak equivalence: a distributed-only cancel that interrupted a region mid-macrostep would prevent that region's `<final>` `<onentry>` from executing in distributed mode while single-process execution would (eventually) run it, producing an observable state-sequence divergence §16.2 explicitly forbids. A future wire pattern explicitly abortting regions on timeout is therefore an explicit E2 non-goal (§16.9) — the minimal docs behaviour above is the architecturally correct move pending a consumer who accepts the weak-equivalence cost.

### 16.6 `<history>` in distributed parallel

Each region partition maintains its own `<history>` states locally. On parallel re-entry, each partition restores its own history without cross-partition coordination. Because (R1) forbids cross-region shared writable data, history states are region-local by construction.

### 16.7 `error.communication` raise policy

Runtime conditions that raise `error.communication`. Each condition pins a machine-readable `reason` code and the `_event.data` shape that carries it (extends §10.7.1 base schema).

| # | Condition | `reason` | Extra `_event.data` fields |
|---|---|---|---|
| 1 | Transport connect or reconnect failure | `transportUnavailable` | `transport: string`, `target: string` |
| 2 | Envelope `send()` returns error from transport API; or an envelope that was never handed to its transport, since it waited for the peer's link (§10.10) or for a checkpoint to be durable (§10.11), when the peer was unbound or its incarnation ended, so that nobody is given it: one that waited out its backoff is row 3 with the attempts made of it, a request row 5, and one its peer's outbox tells row 15 (amended by ADR 0113, the amendment of 2026-12-28; raised by the Rust host core, `Router::remove_peer` and `Router::stand`) | `sendFailed` | `transport: string`, `target: string`, `transport_error: string` |
| 3 | Reliable transport unable to deliver after configured retries | `deliveryExhausted` | `transport: string`, `target: string`, `attempts: int` |
| 4 | Inbound envelope deserialization / schema validation fails | `envelopeCorrupt` | `transport: string`, `codec: "cbor" \| "json" \| "typed" \| "raw"`, `position?: int` |
| 5 | Invoke child device unreachable (transport-level) | `invokeChildLost` | `invoke_id: string`, `target: string` |
| 6 | Parallel barrier timeout (§16.5) | `parallelBarrierTimeout` | `parallel_id: string`, `missing_regions: [string]`, `timeout_ms: int` |
| 7 | Envelope dedup window overflow (sustained rate exceeds window capacity) | `dedupWindowOverflow` | `source: string`, `window_size: int` |
| 8 | Peer machine's liveness signal observed lost. Transport-portable manifestation — Zenoh: `sce/live/<machine>` 2-segment token DELETE; SOME/IP: vsomeip `register_availability_handler` fires `available=false` on the machine-level liveness service in `[0x8280, 0x82FF]` (RFC F.X-4); DDS: a matched writer's LIVELINESS lease expires and the notification reader's `on_liveliness_changed` reports a decreased alive count (requires `transports.dds.qos.liveliness_lease_ms`, §8.2); custom_tcp: the stream to the peer closes — a FIN, a reset, or a keepalive timeout — which is the most direct form of the signal, since a connection-oriented transport holds the liveness evidence rather than inferring it. `transports.custom_tcp.keepalive:` is what extends that from "peer exited" to "peer is unreachable", §16.8.3.) | `peerPartitioned` | `target: string`, `last_seen_ms_ago: int?` |
| 9 | Transport backpressure queue full, outbound envelope dropped (§10.10 `OutboundBuffer` at `max_pending_per_target`, or the §22.3 mailbox of an HTTPS client at `mailbox`); on a binding with durable receipt (§10.11) the send is refused at admit and never accepted, so nothing accepted is dropped: the `window` of the binding, or, on an `https` accepting binding under `receipt: durable`, the client's outbox and what is produced for it and not yet appended at `mailbox` (amended by ADR 0109, decision D10); or, on a binding of `transport: store` (§10.11, "On a store binding"), its queue's envelopes not taken in, as the sending process counts them, at the binding's `window` (amended by ADR 0182, decision D6) | `backpressureDrop` | `transport: string`, `target: string`, `queue_depth: int` |
| 10 | Peer rejected envelope due to authorization failure | `unauthorized` | `target: string`, `transport_status?: string` |
| 11 | Inbound envelope that an active `OrderingBuffer` orders (any pattern but `RpcReply` and `FieldNotify` on a binding without durable receipt, §10.6.4) arrived without `sequence_no` (§10.6.3) | `missingSequence` | *(baseline only — `source`, `envelope_id` carry the diagnosis)* |
| 12 | `OrderingBuffer` fast-forwarded past a missing sequence range after `gap_timeout` expired (§10.6.4) | `orderingGap` | `lost_seq_lo: uint64`, `lost_seq_hi: uint64` (inclusive range of skipped sequence numbers) |
| 13 | Peer region-partition's liveness signal observed lost (§16.4 per-partition liveness; transport-conditional manifestation — Zenoh: `sce/live/<machine>/<partition>` 3-segment token DELETE; SOME/IP: vsomeip `register_availability_handler` fires `available=false` per RFC F.X-3). Orthogonal axis from row 8 — raises intra-machine when one OS process of a `<parallel>`-split machine exits while siblings remain. | `regionPartitioned` | `machine: string`, `partition: string`, `last_seen_ms_ago: int?` |
| 14 | An `RpcReply` carried a live correlation id but arrived from a peer outside the request binding's §14.6 responder set. The correlation entry is **left in place** — the request stays answerable by a declared responder — so this row is the loud-fail that keeps the rejection from being a silent drop. Raised on the receiving (requesting) side. | `rpcReplyFromUndeclaredPeer` | `source: string` (the machine the reply came from), `invoke_id: string` (the invoke it tried to retire) |
| 15 | An envelope held by the §10.10 `OutboundBuffer` waiting for peer readiness exceeded `outbound_buffer.max_age_ms` and was dropped instead of dispatched when readiness arrived; or an envelope kept in an HTTPS client's durable outbox (§10.11, `receipt: durable`) longer than the binding's `retain_ms` without the client acknowledging it, which the outbox let go, `max_age_ms` then the `retain_ms` and the row raised in the session that sent it at its next run (amended by ADR 0109, decision D10); or an envelope for an incarnation of an instance that ended, which its outbox let go with it or never took (amended by ADR 0116, decision D1), or one whose address was given for someone who does not act at the instance now, which its outbox never took (§10.7; amended 2026-12-28), told the same way whatever its age. Orthogonal to row 9: that is a capacity bound observed at admit, this is an age bound observed at drain or at expiry. Raised on the sending side. | `outboundStaleDrop` | `transport: string`, `target: string`, `age_ms: int`, `max_age_ms: int` |
| 16 | A DDS notification reader whose deployment declared `transports.dds.qos.deadline_ms` went a full period with no sample. Distinct from row 8: the peer may be alive and merely publishing slower than declared, which is a different repair. Raised on the subscribing side, from the reader's `on_requested_deadline_missed` status. | `notificationDeadlineMissed` | `transport: string`, `deadline_ms: int`, `missed_count: int` |
| 17 | A machine was restored from a checkpoint (§10.11), and an envelope a peer source sent it after that checkpoint was durable may have been admitted and lost with the process, which neither side can know. Raised once per peer source in each restored session that holds state for it, in the first macrostep after the restore; not raised for a source whose every route to the machine has `receipt: durable`, which loses nothing, nor for a causal route, which repairs what a copy lacks (§10.12), nor for a machine bound over the store, whose rows the reader hands the restored session again until a durable checkpoint of it holds their positions (§10.11, "On a store binding"; amended 2026-12-20 by ADR 0182, decision D3), nor for a client that dials the machine over `https`, whose exchange is answered `200` only once a durable checkpoint holds what it carried, so that the client knows of what was lost (§22.8; amended 2026-12-25 by ADR 0107, decision D5), nor after a `clean` checkpoint. Specified by ADR 0045; raised by the Rust host core's restore (`Endpoint::restore`, §10.11), and by the Kotlin core once it checkpoints. A document that keeps a shared state asks the source again. | `restored` | `source: string` |
| 18 | An envelope on a causal route (§10.12) is tagged with another epoch than the receiver's current view, or by a replica the view does not hold (until view changes land, a second incarnation of a member). It is not delivered, and the vector it carries is not recorded. Raised on the receiving side. | `causalViewMismatch` | `epoch: uint64` (the epoch it was tagged with), `replica: string` (its author's replica identity, RFC 4122 text) |
| 19 | A response on an `https` binding whose dialing side names `verify:` (§22.9) does not verify: it carries no signature of the profile, its signature is of no key of the trust set or does not verify, its `Content-Digest` is not its body's, or it answers another request than the one it came back on (an earlier response replayed). The client takes nothing of it and acknowledges nothing, hands back what the exchange carried as not sent, and tries again on its backoff. Raised once per edge, from the first such response after one that verified, on the dialing side. Specified by ADR 0109 D9; raised by the Rust host core's client and the C++ client, the cores that carry the binding's client. | `responseUnauthenticated` | `transport: string`, `target: string` |
| 20 | An instance of an open machine (ADR 0113) that dials its server over `https` is fenced: the server answers an exchange made under the incarnation the instance holds `412` (§22.4), signed when the binding names `verify:` (§22.9), because that incarnation ended, by its lease running out or by a later confirmation, and with it what the server kept of the instance (its completion records, its mailbox, its outbox). What the instance had handed its binding may or may not have taken effect, and no exchange can tell which. Raised on the dialing side once for each request still waiting on the server, which is forgotten as row 5 forgets one (`invoke_id`), and once for each other envelope the binding held that the server had not acknowledged, which is not sent again (`envelope_id`); a request a checkpoint not yet durable holds, or the binding never carried, waits on and goes under the next incarnation, where the instance acts for nobody; what waited for a person whose incarnation ended is let go of instead, each request as row 5 and each other envelope as row 2, since whoever comes next is another (amended by ADR 0117, the amendment of 2026-12-27; `Router::act_under`). An instance that acts for nobody then joins anew, and the document decides whether to ask again (the end-to-end argument). Raised as well by the restore of an instance from a checkpoint of its own (§10.11), a recovery that ends the incarnation the checkpoint's contents were said under: once for each request the checkpoint names as waiting on the server (`invoke_id`) and once for each other envelope it holds for the server (`envelope_id`), none of which is sent again, since each may have left once the checkpoint was durable. Raised as well on any binding with durable receipt (§10.11) whose peer is unbound for good, once for each envelope it held that the peer had not acknowledged (`envelope_id`; `Router::remove_peer`). Specified by ADR 0113 D4; raised by the Rust host core's client and by the generated C++ router, which its client tells the fence (`ClientEvents::fenced`) before any later answer is taken in (amended by ADR 0181, decision D9), the two cores that carry an instance; the restore from a checkpoint is the Rust host core's alone, since the C++ router keeps none. | `outcomeUnknown` | `envelope_id?: string`, `invoke_id?: string`, `target: string`, `transport: string` |
| 21 | The session of a machine bound over the store (`transport: store`, §14.4) that a send reached refused it: it carries a position of the journals that machine follows (`sessions.position_from`, ADR 0116 D5) that will not come, being above the journal's horizon, or none can be read where it is to be (`status` `invalidArgument`). The refused envelope was taken off the queue, its place in the binding's window is given back, and its receiver's document was told nothing of it. Distinct from row 2, which is a send no transport carried and sending again may mend: this one was carried, read and refused, and sending it again is refused again. Raised in the session that sent it, once for each send refused, with the send's id as `_event.sendid`; carried back through the store by the write that refuses it (pattern 24, §13), so a stop loses none. Specified by ADR 0116, "Amendment of 2026-12-25"; raised by the Rust host core, the one that carries the binding. | `sendRefused` | `detail: string` (why), `sendid?: string` (absent when the `<send>` has no `id`), `envelope_id: string`, `target: string` (the machine), `transport: string`, `status: string` (an `rpc_status` by its declared name) |

**Common fields (§10.7.1 baseline)**: `errorName: "communication"`, `reason: <one of above>`, `detail?: string`, `source?: string` (envelope `source` field for inbound conditions), `sendid?: string`, `envelope_id?: string`, `invoke_id?: string`. These are always available when relevant; the table above lists condition-specific additional fields.

**Delivery semantics**: `error.communication` is raised into the affected machine's external queue (W3C §5.10) and delivered at the next macrostep boundary. Multiple conditions observed within a single microstep produce multiple events (one per condition); coalescing is not permitted because authors rely on one-to-one condition-to-event mapping.

**Scope of synthesis**: `error.execution` events arising from invoke setup (§9.3) or document-level faults retain their W3C-standard semantics. Distribution does NOT synthesize new `error.execution` occurrences beyond what a single-process engine would raise — the only new event class distribution introduces is `error.communication` from the catalogue above.

**Out of scope — mesh-rpc author-level deadline expiry**: `<invoke type="sce:mesh-rpc">` with a `_mesh_deadline_ms` (§9.5 L1318) that elapses before the reply arrives is **not** a §16.7 condition. Per §9.5 L1347 it surfaces as `error.invoke.<id>` with `rpc_status = DeadlineExceeded`, matching the W3C invoke lifecycle. The catalogue above lists transport-layer faults the runtime synthesizes on the peer-observing side; a scheduler-fired local deadline on the caller side is an author-level RPC lifecycle event, not a transport fault, and reaches the document through the invoke-lifecycle channel the author already wires for non-`Ok` `rpc_status`.

**Out of scope — server response deadline expiry**: `server.response_deadline_ms` (§9.5.1) elapsing is likewise **not** a §16.7 condition, on the same reasoning read from the other end. On the server it is not a fault at all — the transport is healthy and the router is releasing state its own engine declined to use. On the requester it arrives as an RPC outcome, carried by the reply channel: `rpc_status = DeadlineExceeded` on the envelope, surfacing as `error.invoke.<id>` for an `<invoke type="sce:mesh-rpc">` caller and as the server-authored `error.rpc.deadline` event for a plain `<send>` caller. Adding a catalogue row would give one outcome two names and force authors to wire both.

**Unknown transport errors**: A transport impl MUST map native errors to one of the catalogue reasons. Unclassifiable errors map to `SEND_FAILED` with `transport_error` carrying the raw transport-native string; `detail` carries a human-readable description. The catalogue is closed at this section — new reasons require a spec revision.

### 16.8 Conformance test harness

**Status (2026-07-31)**: Session E2 scope per §16.9 — the S4 seed has landed, the full harness has not. Present in the tree: `tests/w3c_distributed_manifest.yaml` classifying test417, the `tests/w3c/dist/` tree holding the partition registry and the shared per-partition entry point, the driver `run_distributed.cpp` (the "or C++ test" form §16.8.4 permits, in place of `run_distributed.py`), and a `w3c_distributed_conformance` ctest label carrying that one test; the driver and several mesh fixtures do spawn per-partition OS processes. Absent: the `irp_runner` sweep over the IRP suite — the manifest carries one entry, and its header defers the remaining `<parallel>`-bearing tests to S5+ — and the single-process-vs-distributed cross-comparison that §16.8.1 makes the pass criterion. The seed driver instead decides its verdict from partition exit codes, under the §16.2 property-1 reduction documented in `run_distributed.cpp`. [`docs/SCE_MESH_CONFORMANCE_MATRIX.md`](docs/SCE_MESH_CONFORMANCE_MATRIX.md) is the day-0 map of transport primitives and mesh-runtime invariants the harness consumes as it grows.

SCE Mesh's conformance harness runs the full W3C IRP suite twice per test: once single-process, once distributed. Identical verdicts in both modes is the pass criterion.

#### 16.8.1 Harness architecture

```
irp_runner
  |
  |-- for each test t in tests/w3c/*.scxml:
  |    |
  |    |-- mode = single_process:
  |    |      load t, run via standard AOT engine,
  |    |      collect { final_config, log_output, donedata, raised_errors }
  |    |
  |    |-- mode = distributed:
  |    |      resolve partition plan via tests/w3c_distributed_manifest.yaml
  |    |      for each partition p:
  |    |         spawn ./build/tests/w3c/dist/test_<t>_<p> as OS process
  |    |      wait for all partitions with global deadline (default: 10x local time)
  |    |      collect outputs from each partition, merge via §16.2 equivalence
  |    |
  |    |-- compare single_process vs distributed under §16.2 equivalence
  |    |-- emit PASS / FAIL with diagnostic on mismatch
```

#### 16.8.2 IRP distributable subset

Not every IRP test has distributable structure. Tests without `<parallel>` or `<invoke>` have no W3C-orthogonal split axis; their "distributed" execution is trivially N=1 and adds no signal. These tests remain in the **single-process conformance set**.

Classification in `tests/w3c_distributed_manifest.yaml`. The `distributable` field takes one of four literal values — no "conditional" — so the CI report never conflates an analyzer-merged test with a genuinely distributed one:

| Label | Meaning | Counted toward distributed acid test? |
|---|---|---|
| `yes` | Author-declared partition plan passes analyzer with 2+ effective partitions; test runs N ≥ 2 OS processes. | **Yes** |
| `merged_single_partition` | Analyzer took the path (applied R1/R2), but the result is 1 effective partition. Runs as single process; distributed mode has no new signal. | **No** (reported separately as "analyzer-exercised") |
| `no` | No `<parallel>`, no `<invoke>` — no orthogonal split axis exists. Single-process only. | **No** |
| `forbidden` | Author's partition plan violates R1/R2 in strict mode. Test does not compile with distribution. | **No** (CI fails if a `yes` test regresses to `forbidden`) |

```yaml
# W3C IRP 202 distributed conformance manifest

tests:
  test144:
    distributable: no
    reason: "no <parallel>, no <invoke> — no orthogonal axis"

  test187:
    distributable: yes
    partitions:
      main:    { contains: { parallel_regions: [{ region: p1 }] } }
      worker:  { contains: { parallel_regions: [{ region: p2 }] } }
    inferred_constraints: []

  test230:
    distributable: merged_single_partition
    reason: "writes shared ancestor 'var1' from both regions (R1 violated)"
    effective_partitions:
      merged:
        contains: { parallel_regions: [{ region: p1 }, { region: p2 }] }

  test216:
    distributable: yes
    partitions:
      parent:        { contains: { invokes: [] } }
      child_process: { contains: { invokes: [{ invoke: sub1 }] } }
    notes: "Session F: validates remote invoke lifecycle across processes."
```

CI output example:

```
Distributed conformance report
  yes                        : 42 tests PASS / 42
  merged_single_partition    : 7 tests (analyzer-exercised, no N≥2 signal)
  no                         : 148 tests (single-process only, out of scope)
  forbidden                  : 0 tests
  REGRESSIONS                : 0
```

The acid-test claim is measured against the `yes` bucket only. `merged_single_partition` is a reported-but-not-counted category — useful to verify the analyzer fires on known-shared-data fixtures, but not evidence of distribution.

#### 16.8.3 Transport selection for harness

The harness defaults to `custom_tcp` for inter-partition traffic. `custom_tcp` is a minimal conformance-complete transport (§10.4) built specifically for the harness — zero external dependencies, UUID-v7 envelope framing over TCP stream, local-only (IPv4 loopback). Implementation lives in `sce/mesh/transports/custom_tcp/`.

Alternate transports may be selected per-test via manifest `transport_override: someip | zenoh_keyexpr | shm` for cross-transport regression coverage, but do not change the conformance claim — only `custom_tcp` is the reference path for the CI claim.

**Socket layer.** Because `custom_tcp` is SCE's own implementation, it has no sibling to the escape hatches the other transports carry — there is no `zenoh.json5`, `vsomeip.json` or `cyclonedds.xml` a deployer can reach past the schema with. An option absent from `transports.custom_tcp:` is therefore an option that does not exist. The socket layer is declared there in full:

```yaml
transports:
  custom_tcp:
    listen: "127.0.0.1:9000"
    backlog: 128                    # default 16
    reuse_addr: true                # SO_REUSEADDR on the listen socket
    nodelay: true                   # TCP_NODELAY on every connection
    connect_max_attempts: 20        # dial retries before giving up
    connect_retry_interval_ms: 50   # with the above, ~1 s total
    keepalive: true                 # default false; see below
    keepalive_idle_s: 60            # TCP_KEEPIDLE
    keepalive_interval_s: 10        # TCP_KEEPINTVL
    keepalive_count: 6              # TCP_KEEPCNT
    recv_buffer_bytes: 262144       # SO_RCVBUF; omit for the kernel default
    send_buffer_bytes: 262144       # SO_SNDBUF; omit for the kernel default
```

Every default is the literal the implementation carried before the fields existed, so a deployment that declares none behaves identically to one built before this surface opened. The defaults were chosen for the harness — `SO_REUSEADDR` makes rapid teardowns deterministic, `TCP_NODELAY` removes coalescing jitter from latency measurements, the dial retry covers ctest startup — and each remains a good default while ceasing to be the only obtainable value. `nodelay` in particular is a bandwidth/latency trade a production link may want to decide differently.

`backlog`, `connect_max_attempts`, `connect_retry_interval_ms` and the buffer sizes are rejected at parse time below 1 (`mesh/deploy-invalid-custom-tcp-socket`): each would silently disable what it configures — a zero backlog refuses every connection, zero attempts never dials, a zero interval busy-spins — and omitting the field is how an author takes the default. There are no upper bounds; a backlog ceiling would be a guess at the peer fleet size and a buffer ceiling a guess at the link's bandwidth-delay product, and the kernel clamps what it cannot honour. The buffer fields are named after the Cyclone DDS settings they correspond to (`SocketReceiveBufferSize` / `SocketSendBufferSize`).

Both ends of a link apply the connection-level options through one helper (`detail::apply_connection_options`), so an accepted connection and a dialed one cannot disagree about Nagle or buffer sizing.

**Keepalive is how custom_tcp reaches §16.7 row 8.** A peer that exits cleanly closes its stream, and the client's reader observes that immediately — so `PEER_PARTITIONED` fires without any configuration. A peer that *crashes or is partitioned away* leaves a half-open socket instead: the local end holds a connection nobody is on, and `read()` blocks indefinitely. `keepalive: true` is what turns that case into a bounded detection, with `idle + interval * count` as the latency budget (the defaults give roughly 120 s). It is off by default because enabling it changes when an existing deployment observes a peer disappear.

This makes custom_tcp the fourth transport on that row, and the one that holds the evidence most directly: Zenoh infers liveness from a token, SOME/IP from a service-discovery flag, DDS from a lease it must be told to request — while a connection-oriented transport simply has the connection. The raise is client-side, where the peer's deploy.yaml name is structurally known; a dropped *inbound* connection on the shared `listen:` server carries no peer identity until an envelope names one, so the server side does not raise and does not pretend to.

**Two-process harness (cross-device §9.6 fixtures, §9.6 Session 3 Stage A4 foundation, 2026-04-24).** Cross-device fixtures exercise a real OS-process boundary rather than a two-router-single-process hybrid. The orchestrator is a bash script (`tests/mesh/run_two_process_fixture.sh`) registered via the CMake helper `sce_register_two_process_mesh_test` (`tests/cmake/two_process_test.cmake`). Handshake protocol: (1) the worker binds `Server` to `"127.0.0.1:0"` (ephemeral) and reads back its actual port via `Server::local_endpoint()` (A2); (2) the worker writes one `LISTEN_ENDPOINT=host:port` line to stderr and blocks until SIGTERM; (3) the orchestrator greps the line out of worker stderr (handshake timeout default 5000 ms, overridable via `SCE_TWO_PROCESS_HANDSHAKE_MS`), exports it as `MESH_PEER_ENDPOINT`, and launches the parent; (4) the parent reads `MESH_PEER_ENDPOINT` and feeds it into `TransportRouter::init(PortOverride{ peer_connect_endpoints = {{"worker", endpoint}} })` (A3) so its `Client` dials the kernel-assigned port instead of the deploy.yaml `"host:0"` placeholder; (5) after the parent exits the orchestrator waits 300 ms for the kernel buffer to drain, then SIGTERMs the worker (2 s grace before SIGKILL) and propagates the parent's exit code. `mesh_two_process_smoke` (`tests/mesh/test_two_process_smoke_{worker,parent}.cpp`) exercises the orchestration path using `CustomTcp::Server`/`Client` directly — Stage B cross-device fixtures swap the plain sockets for generated `TransportRouter` pairs without reworking the handshake.

**Two-host harness (cross-device §9.6 fixtures, §9.6 Session 5b foundation, 2026-04-25; made rootless 2026-12-09).** Sister to the two-process harness for transports whose discovery mechanism cannot run over `127.0.0.1` alone. SOME/IP service discovery routes via UDP multicast (default 224.244.224.245); Zenoh peer-mesh discovery convergence behaves differently when both peers share one routing table — both demand a real network stack with distinct IPs, distinct ARP caches, distinct routing tables, and a wire that carries multicast end-to-end. `tests/mesh/run_two_host_fixture.sh` (registered via `tests/cmake/two_host_test.cmake`'s `sce_register_two_host_mesh_test()`) is a sister of `run_two_process_fixture.sh` — same worker-first stderr `LISTEN_READY` barrier, and a configurable post-`READY` settle (`SCE_TWO_HOST_SETTLE_MS`, default 500 ms) covers SOME/IP-SD / Zenoh peer-mesh convergence on the worker→parent direction before the parent process starts. **The orchestrator makes the network for each run, without root.** It re-executes itself under `unshare --user --map-root-user --net`: a user namespace (user_namespaces(7)) gives its maker every capability over the namespaces it then makes and over nothing else, so the orchestrator is root of a new network namespace, the parent's side. There it makes the worker's side, a second network namespace held open by a process that only sleeps, and the veth pair that joins them — `veth-sce-p` at 172.16.10.1 on the parent's side, `veth-sce-w` at 172.16.10.2 on the worker's — with the `224.0.0.0/4` multicast route on both (vsomeip's default SD destination falls inside it; without the route the routing manager flips into a "no peers" state on first sendto). The worker runs on its side through `nsenter --net`, the parent on its own. Nothing is mounted (a container's AppArmor profile refuses mounts), and every namespace ends with the run, so there is nothing to set up before ctest or tear down after it, and two fixtures running in parallel never share a link or a multicast domain — which is why the SOME/IP two-host fixtures no longer share a `RESOURCE_LOCK` and the Zenoh ones take none for their ports. **A machine that does not let an unprivileged process make a user namespace** (a container under Docker's default seccomp profile, a kernel with unprivileged user namespaces off) cannot run the fixtures: the orchestrator first makes the two sides once as a probe, exactly as a run makes them, and when that fails exits 77 with the reason (the ctest `SKIP_RETURN_CODE`, reported Skipped); `bash tests/mesh/run_two_host_fixture.sh --probe` asks the same question by hand. The C++ suite's gate does not count a Skipped case as a pass: it ends 3, could not run, naming the cases (`scripts/gates/cpp-suite.sh`), and its image is started with Docker's default seccomp profile plus two rules, `unshare` into a user and a network namespace and `setns` into a network one (`tools/ci-images/seccomp/user-namespaces.json`, `container_user_namespaces` in its registry entry), since the default refuses both to the unprivileged user the image runs as. The fixtures are registered under `SCE_ENABLE_NETNS_TESTS`, which the main tree's gate configure turns on (`scripts/gates/lib.sh`). This replaced named namespaces `sce-mesh-parent` / `sce-mesh-worker` made once per boot by a root-only `setup_crossdev_netns.sh` and an orchestrator that self-elevated through a narrow sudoers entry; no gate ran as root, so no gate ran the fixtures. A vsomeip socket a root run of that era left under `/tmp` is not writable by the unprivileged run and has to be removed once. The two-tier shape — loopback `custom_tcp` (Session 3 Stage B) + two-namespace `someip`/`zenoh_keyexpr` (Session 5b) — reflects each transport's discovery requirements rather than arbitrary fragmentation: TCP-only transports work over loopback; multicast / peer-mesh transports do not.

#### 16.8.4 Harness build integration

Per test `tests/w3c/testXXX.scxml`:
1. `sce-build` with the distributed manifest entry produces N binaries `testXXX_<partition>` in `build/tests/w3c/dist/`.
2. A harness driver `tests/w3c/dist/run_distributed.py` (or C++ test) invokes each binary, sets up inter-partition transport endpoints, and collects outputs.
3. Outputs are merged via §16.2 equivalence and compared to the single-process run.
4. CTest invokes the harness driver as a single test label `w3c_distributed_conformance`, which expands into one ctest per IRP test.

### 16.9 Incremental delivery: Sessions E1, E2, F

The spec above describes the target state. Implementation is split into three sessions to keep each session's scope tractable; no single session attempts to land all of distribution, purity correction, and full remote invoke at once. Splitting is purely an implementation-sequencing choice — the normative content of this §16 does not change between sessions.

**Session E1 (SCXML purity + mesh-rpc correction)** — no distribution machinery yet:
- Remove `sce:pattern`/`sce:reply-event`/`sce:reply-timeout`/`sce:qos`/`sce:deadline`/`sce:priority` from parser and model; migrate Session C/D tests.
- §14 deploy.yaml external-config integration (`vsomeip.json`, `zenoh.json5`) + 3-way consistency check.
- §13 topology-inferred request/response pairing.
- §9.5 `<invoke type="sce:mesh-rpc">` full lifecycle with `_mesh_*` reserved-name enforcement.
- §13 subscription dual-lifecycle (state-entry auto-symmetry with the eligibility rules above, and deploy.yaml `subscriptions:` for machine-lifetime).
- `docs/MESH_SCXML_COMPATIBILITY.md` published.

**Session E2 (distributed conformance foundation)** — adds the partition machinery and `<parallel>`-only IRP coverage:
- §10.4 Transport Contract and `custom_tcp` reference transport.
- §10.5 mesh runtime dedup layer.
- §10.7 `_event` field wiring for distributed events, including the structured `error.*` convention (§10.7.1).
- §10.8 sender-hold delayed send + cancel.
- §14 `partitions:` schema + deploy.yaml partition resolver with explicit coverage rule.
- §16.3/16.4 distributability analyzer (R1–R4) + cross-region transition auto-merge.
- §16.5 parallel `<final>` barrier runtime, using the dedicated `ParallelRegionDone` wire value 21.
- §16.4 / §16.7 liveness signalling — **Zenoh and SOME/IP row 8 + row 13 paths all landed**. Zenoh emits row 8 + row 13 from a single `sce/live/**` subscriber via segment-count discrimination (§16.4 reference implementation). SOME/IP row 13 (`REGION_PARTITIONED`) lands per RFC F.X-3 (`claudedocs/rfc-someip-region-liveness.md`) on the F.X-2 consolidated SCE app `<machine>_<partition>_sce_app_` using counter+pin-assigned service IDs from the F.X-1-reserved sub-range `[0x8180, 0x81FF]`; SOME/IP row 8 (`PEER_PARTITIONED`) lands per RFC F.X-4 (`claudedocs/rfc-someip-machine-liveness.md`) on the same consolidated SCE app using machine-keyed service IDs from the F.X-4-reserved disjoint sub-range `[0x8280, 0x82FF]`, with multi-partition machines offering the row-8 service from every partition binary (D5 emit-from-every-partition) so peers see `available=false` only when the LAST partition's SCE app exits — matching §10.9 invariant 4. The shared allocator helper `mesh::someip::range_alloc` (extracted at the F.X-4 third-consumer threshold) drives all three SCE-internal SOME/IP service-ID subsystems (invoke `[0x8100, 0x817F]` + region-liveness + machine-liveness). The codegen-emitted handler raises `error.communication` with `reason="PEER_PARTITIONED"` (row 8, populating `target`) or `reason="REGION_PARTITIONED"` (row 13, populating `machine + partition`). Deploy-validator accepts SOMEIP `liveliness:` opt-in for any partition shape (D4-shape-1 implicit row-8 emission); the F.X-3 region-liveness assigner narrows to ≥2-partition machines for row-13 emission scope. Codegen rejects any machine that declares `liveliness:` without an `error.communication` handler (`reject_liveliness_without_handler`), covering both row 8 and row 13 under a single symmetric gate.
- §16.5 barrier-timeout cancel propagation remains an **explicit non-goal** for E2. The root's `error.communication` raise is the sole signal; region-partition cleanup stays author-driven via standard state-leave semantics. Introducing a distributed cancel wire pattern would diverge distributed state sequences from single-process ones (§16.2 weak-equivalence violation) and is deferred until a consumer accepts that trade-off.
- §16.7 `error.communication` raise policy and catalog.
- §16.8.1–16.8.3 harness architecture and `custom_tcp` harness transport.
- IRP distributable manifest covering tests that use only `<parallel>` (no remote `<invoke type="scxml">`). Expected ~20 tests in the `yes` bucket, a handful in `merged_single_partition`, remainder `no`.

**Session F (full remote `<invoke type="scxml">` + complete IRP coverage)**:
- §9.6 full remote session establishment (InvokeStart / InvokeStarted / ChildEvent / ParentEvent / InvokeDone / InvokeCancel / InvokeError wire patterns 14–20).
- §9.6.3 `_event.invokeid`/`origin` wiring for child events.
- §9.6.4 `<finalize>` execution on child events at parent's macrostep.
- §9.6.5 `autoforward="true"` parent → child forwarding.
- §9.6.6 inline `<content>` precompilation in `sce-build`, with the `__sce_synth_invoke__` collision check.
- Extension of the IRP distributable manifest to cover tests using `<invoke type="scxml">`.
- Foreign processor compatibility harness (exercise `error.execution` graceful degrade against an external SCXML 1.0 reference interpreter).
- Mesh Conformance Suite: distributed-only tests exercising §10.4/10.5/10.8/16.5/16.7 edge cases not covered by W3C IRP.

**Session-scoped acid tests** are in the §13 roadmap table (one row per session). The overall conformance claim of §16.1 is satisfied only when Session F lands; E1 and E2 deliver subsets of the claim against documented subsets of the IRP suite.

### 16.10 Relationship to W3C SCXML 1.0 Normative Text

The distributed execution model in this section is compatible with W3C SCXML 1.0 as follows:

- All normative constructs are supported with identical observable behavior, subject to §16.2 weak equivalence.
- No normative behavior is altered; distribution only refines the physical execution model, not the language.
- Extensions (`<invoke type="sce:mesh-rpc">`, `sce:mesh-rpc` as an invoke type URI, and `partitions:` in deploy.yaml) are confined to SCE-specific namespaces and the deploy.yaml file — they do not introduce new SCXML syntax beyond a single implementation-defined invoke type URI (permitted by W3C §6.4).
- A foreign W3C SCXML 1.0 processor loading the same SCXML file executes it as a single-process monolith with identical observable behavior, except for constructs using `<invoke type="sce:mesh-rpc">` (which raise `error.execution` per §6.4.1, handleable by the author).

This completes the conformance claim.

---

## 17. Distributed-Friendly SCXML Design Principles

This section is a design guide for SCXML authors who want their documents to be distributable while preserving AOT performance. It is normative for SCE Mesh tooling defaults (the analyzer encodes these rules) but advisory to authors.

### 17.1 Why design matters for AOT + distributed

AOT compilation reduces state transition cost to ~1-720 ns (§11.1). Transport overhead for a remote event is 50 μs – 2 ms (§11.2) — roughly **100–1,000,000× more expensive**. The arithmetic of distributed AOT performance is therefore dominated by a single question: **what fraction of event traffic crosses partition boundaries?**

A well-designed SCXML document keeps its **hot path** inside one partition and places only **rare, semantically-important boundaries** at partition edges. A poorly-designed document creates shared writable state between regions or frequent cross-region transitions, forcing the analyzer to merge partitions back or (in strict mode) fail the build.

**The same AOT engine that powers single-process sub-microsecond transitions powers each partition in distributed mode.** Distribution does not slow down intra-partition execution; it adds cost only at boundaries. Every good SCXML design principle for single-process performance (locality, minimal shared state, event-driven composition) is **identical** to the principle for distributed performance.

### 17.2 Five principles

**P1 — Actor identity per region/machine.** Treat each `<parallel>` region and each `<invoke>` child as an actor: encapsulated state, message-only interface. Do not reach into a sibling region's `<data>`.

**P2 — Local-state rule: declare `<datamodel>` at the narrowest scope.** The `<data>` that a region mutates should live in that region's own `<datamodel>`. The ancestor scope holds only immutable configuration and values written by exactly one region.

**P3 — Event-driven composition.** Regions and machines coordinate through events, not through shared variables. Where single-process code might read a sibling's counter, distributed-friendly code receives a `counter.increment` event.

**P4 — `<invoke>` as service boundary.** When a subsystem has its own long-lived state and lifecycle — a sensor driver, a worker pool, a subordinate controller — model it with `<invoke>`. `<invoke>` is the natural process-boundary marker: it maps cleanly to a child partition, preserves W3C `<finalize>`/`done.invoke`/`<cancel>` semantics across processes, and keeps the parent's RTC uncoupled from the subsystem's.

**P5 — Respect region boundaries with transition targets.** Do not `<transition target>` to a state inside a sibling region. If control flow needs to coordinate two regions, use an event. If you find yourself wanting a cross-region transition, that is a signal the two states belong to the same region — the parallel decomposition is wrong.

### 17.3 Good vs bad patterns

#### Shared counter — bad

```xml
<parallel>
  <datamodel><data id="shared" expr="0"/></datamodel>
  <state id="producer">
    <transition event="tick"><assign location="shared" expr="shared + 1"/></transition>
  </state>
  <state id="consumer">
    <transition cond="shared > 10"><assign location="shared" expr="0"/></transition>
  </state>
</parallel>
```

Violates R1 (both regions write `shared`). Analyzer auto-merges into a single partition — no distribution benefit. Forcing distribution would require a coordinator, destroying the AOT performance advantage.

#### Shared counter — good

```xml
<parallel>
  <state id="producer">
    <datamodel><data id="count" expr="0"/></datamodel>
    <transition event="tick">
      <assign location="count" expr="count + 1"/>
      <send event="counter.inc"/>
    </transition>
  </state>
  <state id="consumer">
    <datamodel><data id="received" expr="0"/></datamodel>
    <transition event="counter.inc"><assign location="received" expr="received + 1"/></transition>
    <transition cond="received > 10" target="done"/>
  </state>
</parallel>
```

Region-local data, event-only coordination. Distributable. Producer's hot path is `<assign>` + single envelope emit (~1 ns + ~50 μs on remote transport). Consumer's hot path is `<assign>` (pure local). The 10:1 ratio of locally-observed ticks to remote increments means ~90% of work stays AOT-fast.

#### Subsystem lifecycle — bad

```xml
<state id="brake_control">
  <datamodel>
    <data id="motor_torque" expr="0"/>
    <data id="motor_temperature" expr="0"/>
    <data id="motor_duty_cycle" expr="0"/>
    <data id="motor_fault_code" expr="0"/>
  </datamodel>
  <transition event="motor.telemetry">
    <assign location="motor_torque" expr="_event.data.torque"/>
    <assign location="motor_temperature" expr="_event.data.temp"/>
    <!-- ... -->
  </transition>
</state>
```

Parent's datamodel grows with every attribute of the subsystem. Every telemetry event is an external event for the parent — cannot be locally-scoped.

#### Subsystem lifecycle — good

```xml
<state id="brake_control">
  <invoke type="scxml" src="#motor_subsystem" id="motor">
    <finalize>
      <assign location="motor_status_summary" expr="_event.data.summary"/>
    </finalize>
  </invoke>
  <transition event="motor.fault" target="fault_recovery"/>
</state>
```

Motor internals live in the invoked child. Parent sees only high-level events (`motor.fault`) and summary snapshots via `<finalize>`. In distribution, `motor_subsystem` becomes a separate partition — parent/child boundary is natural. Single-process execution is unchanged.

### 17.4 Data locality rules of thumb

- **Hot path locality**: hot event streams (sensor at 1 kHz, game tick at 60 Hz, trading feed) must be serviced by a region that owns all the data they touch. If a hot event triggers a cross-partition read, AOT performance is lost on every tick.
- **Cold path tolerance**: rare events (fault escalation, configuration change, human command) may cross partitions freely. 50 μs once per second is invisible; 50 μs per tick is catastrophic.
- **Snapshot everything immutable**: configuration and sensor calibration at startup, not in the hot path. Region partitions receive snapshots at parallel entry (§16.3 R3); deployments provide constant configs once at process start.
- **One writer per datum**: if two pieces of logic update the same value, combine them into one region or one machine. Multi-writer discipline is harder than event-driven composition and throws away W3C's sequential-consistency guarantee.

### 17.5 When to pick `<parallel>` vs `<invoke>`

Both split state machine logic into concurrent units. Use this heuristic:

| Aspect | `<parallel>` region | `<invoke>` child |
|---|---|---|
| Lifecycle | Active whenever the enclosing parallel is active | Independently started/ended via `<invoke>`/`<cancel>` or child `<final>` |
| Shared datamodel | Ancestor scope (limited writes per R1) | None (own datamodel) |
| Best for | Concurrent aspects of a single entity (e.g., a car's braking + steering monitors simultaneously) | Subsystem with its own lifecycle (e.g., a worker job, a long-running sensor, a remote service) |
| Distribution fit | Natural for symmetric concurrent aspects | Natural for asymmetric client-subsystem relationships |
| Termination | All regions run until the parallel itself exits | Child exits on own `<final>`, on parent-issued `<cancel>`, or on invoking-state exit |

Concretely: **if the two things have the same lifetime, use `<parallel>`. If one thing's existence is conditional on the other, use `<invoke>`.**

### 17.6 Design checklist before distribution

Before adding `partitions:` to a deploy.yaml:

1. Run `sce-build --analyze-partitions <machine.scxml>`. It prints the dependency graph, shared-data violations, and cross-region transitions.
2. For every violation, choose: move `<data>` to a narrower scope, replace shared writes with events, or collapse the regions (they were never truly orthogonal).
3. Once the analyzer reports zero violations, the document is partition-ready. Any partition plan that respects the analyzer's constraint groups will compile.
4. Benchmark both modes. If distributed mode is slower by more than expected transport cost × cross-partition event rate, the hot path is crossing boundaries — revisit regions' data ownership.

### 17.7 Heterogeneous deployment as a first-class use case

A well-designed SCXML document supports radically heterogeneous deployments from the same source:

- **Single-process**: entire document in one binary. IRP tests, unit tests, monoliths.
- **Multi-process same host**: partitions on one machine via SHM or `custom_tcp`. Load distribution across cores; process-level fault isolation.
- **Multi-host same LAN**: partitions across devices via SOME/IP, DDS, or Zenoh. Automotive ECUs, factory-floor PLCs.
- **Hybrid edge/cloud**: hot-path partitions on the edge, rare/bulky partitions in the cloud via gRPC. IoT, telemetry.
- **Security-isolated**: sensitive partition (authentication, crypto) in a TEE/SGX enclave; rest in normal-world. Zero-trust architectures.

Each deployment is a different `deploy.yaml` against the **same SCXML source** and the same AOT-generated binaries (per target). This is the payoff of distributed-conformance discipline: one logical design, many physical realizations, no runtime interpretation.

---

## 18. WebSocket Binding

The binding a host-level Mesh core — the Rust `sce-rust-mesh` crate and the Kotlin `sce-kotlin-mesh` module — uses to join a machine on a phone or in a browser to a machine on a server: one WebSocket (RFC 6455) connection per pair of machines, carrying envelopes both ways. It exists because every platform has a native WebSocket client, and a connection that starts as HTTPS on 443 passes the proxies and firewalls a phone meets.

It is not a generated C++ transport: `mesh_transport.h.jinja2` has no arm for it, and the §10.4.2 registry lists it as `served_by: HostCore`, so a machine generated for C++ with a `wss` binding is refused. What this section fixes is the wire, so that any two implementations of it interoperate.

Amended by ADR 0117 (Not in scope). A page joins a server as a browser node over the `https` binding (§22.8), whose client core needs no socket held open. A page's own shell of this binding is a record of its own, and the clients of the table below (§18.4) are those of the host cores.

A binding names it as `transport: wss`. The side that dials carries `url: wss://<host>[:<port>][<base>]`, with no query or fragment, because the core appends the §18.1 path after it. `ws://` is accepted only for a loopback host. The side that accepts carries no `url`, so which side dials is read from the binding and cannot disagree with a second key. `keepalive_ms` sets the §18.3 ping interval. What the host cores route over it is a `<send>` and its delivery (`FireForget`, §8.2), and a request with its reply (`RequestReply`): an `<invoke type="sce:mesh-rpc">` is kept by its wire `invoke_id` until the reply, its deadline or its cancel ends it (§9.5), and a `service.response.*` the peer table names goes out as the reply to the request being handled (§10.7). A pattern that needs a subscription or a field is refused at build time, rather than delivered as a plain event by a core that keeps no state for it. A `reply_from:` wider than the binding's own target stays refused until a reply from a second peer is under test.

### 18.1 Connection and Peer Identity

- One connection per (client machine, server machine) pair. The client dials and the server accepts; the server never dials, because a phone has no address to dial.
- The client opens `wss://<host>[:<port>]<base>/sce-mesh/<version>/<client>`, where `<client>` is the connecting machine's name — the `source` its envelopes carry — and `<version>` is the version of this binding the link speaks, a number `sce:std/mesh/link_version` declares, in decimal with no leading zero: `1` (`bare`), whose messages are envelopes as they are, or `2` (`framed`), whose messages are link frames (§18.2). A client of a host core dials `2`; a server of one serves both. A machine name is a path segment as it is; a name a path segment cannot carry cannot use this binding.
- The server learns the client's name from that path; the client knows the server's from its own binding (the `#peer` it sends to). Neither side sends a name in-band.
- What arrives on the connection is from the machine its path, or the URL the client dialed, names: an envelope whose `source` names another machine is dropped before the core keeps anything of it (§10.9 invariant 10), unless the binding is causal (§10.12).
- A server answers the upgrade with HTTP 404 for a version it does not speak or a name it has no binding for, rather than accepting a socket it cannot route. So a client of version `2` is refused by a server of version `1` before it writes anything, and a frame that names one member never reaches a relay that would read it as a bare envelope and forward it to every member.
- Who may claim a name is authentication, which this binding leaves to the deployment — a bearer token in the upgrade request, or a TLS client certificate. An implementation passes through whatever headers its host adds.
- `ws://` without TLS is for a loopback test only.

### 18.2 Framing

- Each WebSocket binary message carries exactly one message of the link's version, with nothing before or after it. Under `bare` (`1`) it is one envelope: its CBOR bytes (§7.5). Under `framed` (`2`) it is one link frame (`sce:std/mesh/link_frame`, §13): the envelope's CBOR bytes as its author wrote them, and the member of a group the node at the other end forwards it to alone, or none. Fragmentation is RFC 6455's; a receiver hands on the reassembled message.
- **What a frame names.** A frame that names no member is for the node at the other end of the link, as a bare envelope is: an endpoint takes its envelope, and a relay forwards it to every other member of the group it realises. A frame that names a member is for that member alone: a relay forwards its envelope over that member's link and no other, and the member reads it under the name it dialled the relay by, the group's. A node that forwards nothing takes the envelope of a frame that names it and drops one that names another member. The answer to a causal vector goes so, to the one member whose vector asked (§10.12; ADR 0085, section 3.4).
- **The relay of a group.** A group whose medium has no topic is realised by a relay every member dials by the group's name, which runs no machine and reads nothing of an envelope (ADR 0085, section 3.2). It forwards each envelope as it came, written in the version of the link it goes on: a frame for the group to every other member whose link is up, a frame for one member to that member's link alone, and a bare envelope as a frame for the group. A member whose link is down misses what is forwarded meanwhile, and the causal layers repair it. The Rust core's `relay::GroupRelay` is that rule as a state machine that moves nothing, for a relay over this binding or over §22.
- A text message is a protocol error, and the receiver closes the connection with status 1003.
- A message that is not a frame of its link's version (key 0 names another version, or bytes follow the frame) is handed to the core as it is; an envelope that does not decode is the core's to report (§16.7 row 4, `codec: "cbor"`); the connection stays open. An envelope is no frame and a frame no envelope, since key 0 of the one is a byte string and of the other a number, so neither is read as the other.

### 18.3 Readiness and Faults

- A binding becomes ready (§10.10) when the upgrade completes, on both ends, and what the core held while it was not ready is released then.
- A close, an I/O error, or a ping left unanswered for one keepalive interval ends readiness: §16.7 row 1 `TRANSPORT_UNAVAILABLE`, once per ready-to-not-ready edge.
- A message the socket refused is §16.7 row 2 `SEND_FAILED`, or under the binding's retry policy is sent again and at worst becomes row 3 `DELIVERY_EXHAUSTED` (§10.10).
- An envelope still queued when the link closed is told back to the core with the attempts the core queued it with, and the core counts the failure on from them (amended by ADR 0181, decision D12): a send each link closes on is given up as row 3 after the policy's last retry, as one the socket refused each time is.
- After a close the client reconnects on its own backoff; each reconnect that completes is a new ready edge.
- Each side pings once per keepalive interval, 30 s unless the deployment sets another.

### 18.4 Implementations

| Core | Server | Client |
|------|--------|--------|
| Rust `sce-rust-mesh`, feature `wss` | tokio + tokio-tungstenite | tokio + tokio-tungstenite |
| Kotlin `sce-kotlin-mesh` | — | OkHttp |
| Swift `SceMesh`, package `SceMeshWss` | — | SwiftNIO (`NIOWebSocket`, `NIOSSL`) |

The Swift client is a package of its own beside the core, as the Rust core's `wss` feature is: the core `SceMesh` has no network dependency, and a host with a transport of its own does not resolve SwiftNIO. SwiftNIO and not Foundation's `URLSessionWebSocketTask`, because the latter needs a libcurl built with WebSocket support on Linux and the distributions' builds list no `ws` or `wss` protocol: a client that cannot be run in the lane that builds it is a client nothing holds. Its tests run it against a real WebSocket server in the package and against the Rust core's server machine (`wss_peer`) over one socket.

The adapter is the only code per language that this binding adds: it moves bytes and readiness between a socket and the core (`receive`, `peer_ready`, `peer_not_ready`), and every decision — ordering, duplicates, buffering, retry, which §16.7 row — stays in the core, which is the same generated rules on every language.

## 19. Host Mesh Router

How a machine generated for a backend other than C++ reaches a Mesh core. C++ keeps its own route — the generated `TransportRouter` takes a Mesh send through its mesh-send hook — and nothing here changes it. The C++ Interpreter takes this section's route for a request and keeps its own for a send (docs/adr/0084, D6): a `sce-static` document reaches it through `sce-codegen lower`, which keeps an `<invoke type="sce:mesh-rpc">` as written, and the Interpreter hands the router registered with `StateMachine::registerMeshRpcInvoker` the request the lowering below gives the generated backends, held to it field for field (`sce-build/tests/fixtures/host_processor/host_request_cases.json`). Its send leaves through the target its host registers under the Mesh scheme (`SendHelper::MESH_TARGET_SCHEME`), and a child's through the child's router (§21); a send is not lowered to `sce:mesh` for it.

- **Lowering.** On every other backend the build rewrites a `<send>` whose literal `target` names a peer (`#` followed by a name that does not start with `_`, the same predicate as `SendHelper::isMeshTarget`, held to `tests/mesh/mesh_target_cases.json`) and whose `type` is absent or the SCXML Event I/O Processor to `<send type="sce:mesh">`, served by the host. The send then travels the host-served path every backend already has: its arguments evaluated once, its delay honoured, its `<cancel>` reached.
- **Run-time targets.** A `<send>` whose `targetexpr` may name a peer — no `typeexpr`, and a `type` that is absent or the SCXML Event I/O Processor — cannot be lowered, because the peer is only named once the expression is evaluated. The send site evaluates the target once and asks the same predicate of the value: a peer takes the host-served path above with type `sce:mesh` and the evaluated target, and anything else takes the path it always did. An evaluated target that is empty is still `error.communication` (W3C SCXML C.1), asked first. The machine carries the host-send surface whenever such a `targetexpr` exists — on C11, whose registry is otherwise emitted only for a declared host type, that means one registry per machine with such a send. The rule is exercised by `integration_resources/a_peer_named_at_run_time_reaches_the_router/` on every backend this section covers.
- **Requests.** An `<invoke type="sce:mesh-rpc">` (§9.5) is lowered on the same backends to a host-served invoke of that type, so it travels the host-invoke path every backend already has: started at the end of the macrostep that entered its state, cancelled when the state exits, and ended by exactly one `done.invoke.<id>` or `error.invoke.<id>`, which the router reports through the runtime's completion and failure calls, naming the event's `origin` and `origintype` itself. The envelope `type` and deadline reach the router as the literal `<param>`s `_mesh_event` and `_mesh_deadline_ms`. The deadline is the router's to keep, not the engine's — only the router can tell a peer that has not answered from one that cannot be reached — so it is never lowered to `_sce_deadline_ms`. The rule is exercised by `integration_resources/a_mesh_request_reaches_the_router/` on every backend this section covers.
- **Manifest.** `sce-codegen generate` reports `needs_mesh_router: true` on its manifest (SCE_ERROR_CONTRACT.md §10.1) when the machine has such a send or request and the backend routes it through the host, so the host learns it must register a router from the build rather than from the first send. Beside it, `child_mesh_routers` lists the `<invoke type="scxml">` sites whose child needs a router of its own (§21): the invoke's id, the stem of each document the site may start, and the child's own such sites.
- **Registration.** The host registers its router — `sce-rust-mesh`'s or `sce-kotlin-mesh`'s endpoint, or its own — with the runtime's dedicated calls. For sends: `register_mesh_router` (Rust, Python), `registerMeshRouter` (Kotlin, Swift), `RegisterMeshRouter` (Go), `sce_host_registry_register_mesh_router` or the machine's `_register_mesh_router` (C11). For requests: `register_mesh_rpc_invoker` (Rust, Python), `registerMeshRpcInvoker` (Kotlin, Swift, the C++ Interpreter's `StateMachine`), `RegisterMeshRPCInvoker` (Go), `sce_host_invoker_register_mesh_rpc_invoker` or the machine's `_register_mesh_rpc_invoker` (C11). On the Interpreter the router ends a request through `completeHostInvoke` and `failHostInvoke`, from any thread: an ending made while another thread runs the machine is posted to its inbox and judged by the token check there (ARCHITECTURE.md "Engine Threading"). With no router registered a request raises `error.execution`, the §9.5 degradation.
- **Children's routers.** A child session started by `<invoke type="scxml">` is given no router by the registrations above, which are its parent's. The host registers, beside them, one factory for the routers of the machine's children (§21.3): `register_child_mesh_routers` (Rust, Python), `registerChildMeshRouters` (Kotlin, Swift, the generated C++ engine, the C++ Interpreter's `StateMachine`), `RegisterChildMeshRouters` (Go), `sce_host_registry_register_child_mesh_routers` or the machine's `_register_child_mesh_routers` (C11). It is one call for sends and requests: what it answers serves the child's `sce:mesh` sends and its `sce:mesh-rpc` requests, holds what arrives for the child, and answers for the child's own children.
- **Reservation.** The `sce:` prefix is SCE's own: a host may not declare a type under it to the build (`cli/reserved-host-type`), and the general registrations — `register_event_processor` / `register_invoker` and their spellings — refuse one at run time. A router is therefore only ever installed by a call that names itself one; a handler registered as `sce:mesh` or `sce:mesh-rpc` by accident would otherwise take every Mesh send or request with nothing on the wire saying so. Every copy of the rule reads `sce-build/tests/fixtures/host_processor/reserved_type_cases.json`.
- **Errors.** The two ways a Mesh send can fail before a peer answers are different faults and raise different events. No router registered is a configuration fault of the host and raises `error.execution`, as any host-served send with no handler does (W3C SCXML §6.2.5). A registered router that cannot reach the peer raises `error.communication` itself, with the §16.7 row that says why. The two engines with a route of their own say the same: the generated C++ engine when no mesh send callback is set, and the Interpreter when its target factory holds no router under the Mesh scheme (`SendHelper::MESH_TARGET_SCHEME`, which a host registers with `registerTargetType`). Neither hands the event back to the machine that sent it, which would take a peer's event for its own.
- **Peer table.** For a backend with a host core (`--lang rust`, `--lang kotlin`, `--language swift`), `sce-codegen generate --deploy` emits the machine's peer table instead of a transport header: `<document>_mesh_peers.rs` (a `sce_rust_mesh::peers::Machine` const), `<Document>MeshPeers.kt` (a `com.sce.mesh.MeshMachine`) or `<Document>MeshPeers.swift` (a `SceMesh.MeshMachine`). It holds the machine's name as deploy.yaml keys it — the `source` its envelopes carry — its §10.5 window and §10.6.1 gap timeout, and one entry per bound peer, whether or not the document sends it anything: the router takes in what comes from the peers of its table and from nobody else, so a client the machine only hears, or whose reads its host answers (§14, `readable:`), stands in it. Each entry has the peer's `PeerConfig` and a `PeerLink` saying whether this side dials the peer's `url` or accepts it (§18.1), or, for a `zenoh_inbox` peer, that the host's one Zenoh session reaches it (§20), or, for a `store` peer, that the queue of the two machines in the session store reaches it, with that queue's window and the receiving pool's keying, by which a send is keyed (`PeerLink::Store`; §14.4, "Bound over the store"). The `PeerConfig` is decided from the binding by the same function the C++ router's per-target members are decided by: dedup, ordering and its sequence stamps, the §10.10 buffer when the machine declares one and the transport has a readiness edge, and the retry policy. The two cores therefore cannot read one binding two ways. A host builds its router with `router()` and opens one connection per `PeerLink`. The table is data only; every rule stays in the core. The templates live under `templates/mesh_router/<lang>/`, not `templates/mesh/<lang>/`, because the latter is what gives a backend a generated router (§9.5's `generated` route), and a backend has one route for a request, not two.
- **What a host core refuses.** Every transport the machine is bound over must be one the §10.4.2 registry marks `served_by: HostCore` (`mesh/codegen-unsupported-transport`, offering the ones that are). A deployment feature only the generated C++ router has is refused by name (`mesh/codegen-host-core-unsupported`) rather than left out of a table that would still build: a `server:` block, a device `transports.custom_tcp.listen:` endpoint, `partitions:` routes, or a remote `<invoke type="scxml">` peer. A pool of sessions is served by a host core in its keyed form only (amended by ADR 0107, decision D3): a machine with `sessions:` (§14.4, "Keyed session pool") is served by the Rust core's `pool` module, its peer table carrying the key source, the key's bound and `idle_ms`, while the `server:` block's declared instances stay the C++ router's and are refused here as before. A backend whose core does not serve the keyed form, the C++ router and the Kotlin and Swift host cores among them, refuses `sessions:` (`mesh/codegen-keyed-pool-unsupported`); a C11 host and a Rust one generated `--no-std`, which have no core, keep the pool in storage they lend, as §14.4 says (amended by ADR 0113, decision D7, on 2026-12-05). So is a transport the registry marks `served_by: HostCore` that the backend's own core has no adapter for: the adapter is the hand-written part of a core (§18.4, §20.4), and the cores do not carry the same ones, so `zenoh_inbox` is refused for `--lang kotlin` and `--language swift` rather than emitted as a peer table their cores have no `PeerLink` to read, and `https` (§22) and `store` (§14.4, "Bound over the store") for every host core but Rust's.
- **Checkpoint and durable receipt.** A host core is where §10.11 lives: it checkpoints a machine the deploy declares `persistence: checkpoint` (the saved tree and every endpoint of it, in one document the host writes durably), holds each envelope until the checkpoint that produced it is durable, raises `RESTORED` after a restore (§16.7 row 17), and carries `receipt: durable` over the transports it has adapters for (`sce-rust-mesh`: `wss`, `zenoh_inbox`; `sce-kotlin-mesh`: `wss`; an `https` server of `sce-rust-mesh` whose endpoint checkpoints answers an exchange only once a durable checkpoint holds its envelopes, §22.8). A host with a router of its own is told by the manifest which of its bindings are durable and carries the contract itself. Specified by ADR 0045 and built in `sce-rust-mesh` (ADR 0107, D5): the host declares `persistence:` and `receipt:` to the core while the deploy parser does not yet read them, takes checkpoints in three steps (seal, durable write through a `CheckpointSink`, report durable), keeps them in a `SessionStore` with each tree's earliest due, and wakes a stored session when its earliest send comes due (§10.11, "How a Rust host takes a checkpoint" and "Timers of sessions that are not loaded"). Not yet in `sce-kotlin-mesh` (§10.11, "Status").
- **Open machines.** Amended by ADR 0113 (decisions D3 and D7). A host core binds an instance of an open machine at the router's one lookup: a peer bound by its name; else an instance of an open machine, bound as `<machine>/<instance>` under its machine's one `PeerConfig` while fewer than `max_instances` are (`Router::open_machine`); else `UnknownPeer`. Receive, send, readiness and restore all ask it, so a name is bound by one rule; its responder is the instance itself (`Responders::Instance`), and an instance of a durable binding takes its outbox's window when it is bound (`Router::open_windows`). The generated peer table lists the open machines (`Machine::open_peers`), and `Listening::admits` answers whether an `https` server takes a name, from that table, so a program writes no predicate to widen. A host whose machine is an instance speaks as it (`Router::speak_as_instance`). Only the Rust host core serves an open machine. An instance of one is generated for Rust and for C++ (amended by ADR 0181, decision D8): the generator asks two questions, whether a backend runs a machine as an instance (`runs_as_instance`: Rust and C++) and whether it serves an open machine (`serves_open_instances`: Rust alone), so the generated C++ router of a machine that is itself open runs as an instance under `receipt: transport`, and every other machine of such a deployment is refused on C++ as on every backend but Rust (`mesh/codegen-open-instances-unsupported`). A third question is asked of a backend that runs a machine as an instance: whether its client core brings the proof of a person (`brings_a_proof`: Rust alone). Where the deployment takes an instance only with one (`members.person.proof: required`), the open machine is refused on C++ by a code of its own, `mesh/codegen-person-proof-unsupported`, until that core has the word (amended by ADR 0117, the amendment of 2026-12-27).

## 20. Zenoh Binding

The binding a host-level Mesh core uses to join machines over a Zenoh network instead of one WebSocket per pair: every machine opens one client session to a Zenoh router and reaches every other machine through it. It exists because a server that holds thousands of devices needs a router that can be scaled out by adding routers, and Zenoh's routers do that. The binding is a Zenoh client and does not depend on which router answers: any router of the protocol version the implementation pins (§20.4) carries it.

It is a host-core binding, like §18, and not a generated C++ transport: `mesh_transport.h.jinja2` has no arm for it, and the §10.4.2 registry lists it as `served_by: HostCore`, so a machine generated for C++ with a `zenoh_inbox` binding is refused. A binding names it as `transport: zenoh_inbox`, and it is not `zenoh_keyexpr`, the C++ template Zenoh transport of §15 (a key expression per target, a required `key:`, a queryable for a request): that is a different wire, and the two cannot reach one another. The two names say how each is addressed: `zenoh_keyexpr` by a key expression a binding writes, `zenoh_inbox` by a machine name, which is a machine's inbox key (§20.1). The bare name `zenoh` is neither: it is an unknown transport name. It carries no binding key: the peer is the `#peer` the binding is keyed by, the key of §20.1 is derived from the two machine names, and the router endpoints are the host's own client configuration. What the host cores route over it is what they route over §18 — a `<send>` and its delivery (`FireForget`) and a request with its reply (`RequestReply`) — and a pattern that needs a subscription or a field is refused at build time. The peer table of §19 names it with a `PeerLink` that carries no parameters, and the host opens the one client session of §20.3 itself. Only the Rust and the Swift cores have this adapter (§20.4), so a peer table for `--lang kotlin` that names it is refused (`mesh/codegen-host-core-unsupported`). What this section fixes is the keys and the readiness rule, so that two implementations of it interoperate.

### 20.1 Key Space and Peer Identity

- Every key of the binding starts `sce-mesh/1`, where `1` is the version of this binding.
- A machine's inbox for what machine `S` sends it is `sce-mesh/1/to/<R>/<S>`, where `<R>` is the receiving machine's name and `<S>` the sender's. The sender's name is in the key because the core must be told who an envelope came from (`receive(peer, bytes)`), and a name in the payload is whatever the sender wrote.
- A machine subscribes `sce-mesh/1/to/<R>/*` and nothing wider. It learns the sender's name from the last chunk of the key. A key whose last chunk is not a name, or a name the machine has no binding for, is the core's to refuse, as in §18.1, and so is an envelope whose `source` is not that name, unless the binding is causal (§10.9 invariant 10).
- A machine name is a Zenoh key chunk as it stands: RFC 3986's unreserved characters, the same rule §18.1 states for a path segment, so a name that can use one binding can use the other. A name a chunk cannot carry cannot use this binding.
- Who may publish under a given `<S>` is authentication, which the router decides: an access-control rule on the publisher's session for `sce-mesh/1/to/*/<S>`. The binding does not ask the network whether a sender is who its key says.

### 20.2 Framing

- Each `put` carries exactly one envelope: its CBOR bytes (§7.5), with nothing before or after them. The payload has no encoding the receiver must read; it is bytes.
- Congestion control is `Block`, not `Drop`: an envelope is the unit the core's delivery rules count, and one the network dropped without telling the sender is one the core would wait for. Reliability is the session's default, reliable.
- An envelope that does not decode is the core's to report (§16.7 row 4, `codec: "cbor"`); nothing is closed, because there is no connection to close.

### 20.3 Readiness and Faults

- A machine declares a liveliness token on `sce-mesh/1/up/<R>` and subscribes to `sce-mesh/1/up/*` with history, so a machine that opens after another still learns it is up. The inbox is subscribed before the token is declared: a machine that sees another come up can send to it at once.
- A token that appears for a machine other than the observer is that machine's readiness (§10.10), which releases what the core held for it. A token that ends is the end of readiness: §16.7 row 1 `TRANSPORT_UNAVAILABLE`, once per ready-to-not-ready edge. A machine's own token is not an event for it.
- The token ends when the machine's session closes or the router's lease on it expires, so a crashed machine is reported by the network and not by a keepalive of this binding's own.
- The session to the router can end too (a router restart, a lost network), and then the router ends this machine's own token, so the others see it lost, while nothing tells this machine who left in the meantime: a client that dialed again and declared again would replay only the tokens that exist now, and a peer it had marked ready that left during the gap would stay ready for good. So the client tells the binding when its session ended, however soon a router answers again, and the binding tells the core every peer it had ready is lost, once each (§16.7 row 1, as for a token that ends), and answers a send with a retryable failure from then on. A fresh session's presence history announces exactly the peers that are still there as ready again. A departure during the gap cannot be missed, because everyone was lost first.
- What a machine declared is of the session it was declared on. A client does not dial again by itself and declare the token there, not even for the moment until it has noticed that its session ended: the router would tell every other machine that this one is up, and then that it is lost, for a machine whose binding is over. So a machine whose session ended is announced again by a new binding and by nothing else, and what the others may see of one that is gone is its old token, until the router has seen its link close or its lease run out.
- The plain binding (`open_with`) is over when its session is. The binding that reconnects is `open_reconnecting`: it opens the first session on the caller's thread, so an address that does not answer is an error at once, and on each end it waits a backoff (250 ms doubling to 30 s with jitter by default, reset by a session that was made), makes a new client, and sets the machine up again in the same order as the first time. Its events are one channel through every session, in order: the losses of the one that ended, then the readiness of the next. A send while no session is open is a retryable failure that does not wait for the reconnection.
- A put the session refuses is §16.7 row 2 `SEND_FAILED`, or under the binding's retry policy is sent again and at worst becomes row 3 `DELIVERY_EXHAUSTED` (§10.10).
- A put to a machine whose subscriber is not there is not an error to the sender: Zenoh delivers to subscribers and has no acknowledgement. Readiness is what keeps the core from sending before the receiver is up; an envelope in flight when the receiver goes away is lost, which is what §10.5's duplicate suppression and the request deadline of §9.5 already exist for.

### 20.4 Implementations

| Core | Client |
|------|--------|
| Rust `sce-rust-mesh`, feature `zenoh` | upstream `zenoh` crate, pinned to the version the router implements |
| Kotlin `sce-kotlin-mesh` | — |
| Swift `SceMesh` (`ZenohInbox`, `ZenohReconnectingInbox`) | none in this repository: the host supplies a `ZenohClient`; `SceMeshZenohKit` holds an in-memory router for tests |

The binding talks to its client through a trait, `ZenohClient` in `sce-rust-mesh`'s `inbox` module, of four synchronous operations: subscribe to a key expression, subscribe to presence with or without history, declare a presence token, and put bytes with Block congestion control (§20.2). The key layout, the name check, the order the session is set up in, the filter that keeps a machine's own presence from reaching it and the mapping from what arrives to readiness, loss and receipt are the binding's own and are one copy whichever client is plugged in. Upstream's `zenoh` crate is the implementation in this repository; another client implements the trait in its own repository and is held to the same behaviour tests, which are in `sce-rust-mesh` behind the feature `conformance` as functions over a harness that connects one client per machine to a router.

A client also tells the binding when its session ended (`ZenohClient::on_session_end`, §20.3); a client that cannot detect that says so in its own documentation and is not held to the resync test of the kit. Upstream's session reconnects by itself, dialing its configured addresses again with no wait as its link closes, declares again what it held, and never reports the loss. So upstream's client takes the addresses away once the session has its link, watches the link, closes the session when it is gone, and then tells the binding. It refuses a configuration of another Zenoh mode than a client's: a peer or a router keeps several links, and none of them is the session whose end §20.3 tells. The `reconnect` module of `sce-rust-mesh` holds `open_reconnecting`, which takes a `ClientFactory` (how a new client is made) and a `Backoff`, and reopens the binding on a new session each time one ends; the kit's resync test kills a real router and starts it again on the same address, and is run beside it on a router in the test's own process that is replaced with no time between the two, which is the order a client that dials again by itself fails on.

The Swift core carries the binding and the seam and no Zenoh library, because a client that speaks to a real router belongs to the repository that owns that dependency, whose build depends on this one and not the other way round. `ZenohClient` is a Swift protocol of the same four operations, the end notice and a `close`; `ZenohInbox` is the binding on one client (it is a `Transport`, and it gives the host the core's events through a sink), and `ZenohReconnectingInbox` reopens it on a client from a `ZenohClientFactory` with a `ZenohBackoff` (250 ms doubling to 30 s, spread by 20 percent either way) on a `ZenohScheduler` the host chooses. What the core is told stays in one order through every session: a session's losses at its end are queued before the next session's first event. The kit is `SceMeshZenohKit`: an in-memory router that states what the binding relies on of Zenoh, and `ZenohConformance`, the scenarios of the Rust kit read as the events a binding gives its core (a client in another repository runs them over its own `ZenohHarness`). The in-memory router passes them, and five clients that each break one promise of the seam fail them by name, which is what says the scenarios mean something.

The adapter is the only code per language that this binding adds: it publishes the core's bytes, subscribes the inbox and the presence, and turns what arrives into `receive`, `peer_ready` and `peer_not_ready`. Its test (`zenoh_through_a_router`) runs two machines through a real Zenoh router. The harness speaks the command line of the reference router, upstream's `zenohd` (`--listen`, `--connect`, `--no-multicast-scouting`), picks each router's port and takes a router as ready once it accepts there; `ZENOH_ROUTER_BIN` names the router, `zenohd` on the `PATH` when unset. The router needs the liveliness plane §20.3 rides on, which `zenohd` has.

## 21. Child Sessions in Mesh

A child session started by `<invoke type="scxml">` can take part in Mesh as any machine does: under a name of its own, through a router its parent gives it, so a peer cannot tell it from a machine its host started (docs/adr/0043). Before this a child had no route to a peer on most engines (its send raised `error.execution`), and on the Interpreter it had its parent's, which sent the child's event under the parent's name.

### 21.1 Identity

- A child that talks to its peers is a machine of the deployment: a `machines:` entry (§14) that carries `invoked_by: {machine: <parent>, invoke: <invoke id>}` in place of `source:`. The entry's key is the child's name on the network: the `source` its envelopes carry and the `#name` a peer sends to. The child's document is the one the parent's `<invoke>` names, so the entry names none.
- The parent is a machine of the same device, and the chain of parents ends at a machine with a `source:`. A grandchild names its parent's entry, which is a child entry itself.
- One `<invoke>` site is one machine. A document invoked from two sites is two machines; one site started again (a state entered again, a restored parent) is the same machine to its peers, and its sequence streams continue under its name (§10.9 invariant 5).
- The `<invoke>` has a literal `id`: an id the processor generates, or one written to an `idlocation`, names a different invocation on every start and cannot name a machine.
- A child entry carries the per-machine sections a host core reads (bindings, dedup, ordering, `outbound_buffer`) and none of its parent process's (`platform:`, `scheduler:`, `memory:`).
- A child talks to its peers when its document has a `<send>` whose literal target names a peer, or an `<invoke type="sce:mesh-rpc">`, or when it starts a child that does. Over a hybrid `<invoke>`, every candidate counts, since the build cannot know which the value will name.

### 21.2 What the Build Refuses

Each fault is refused with a code of its own, of stage `mesh-deploy`:

| Code | Fault |
|---|---|
| `mesh/deploy-child-entry-shape` | the entry has neither `source:` nor `invoked_by:`, has both, or carries a section of its parent's process (the fix removes it) |
| `mesh/deploy-child-unknown-parent` | `invoked_by.machine` is no machine of the child's device, or the chain of parents comes back on itself (the fix offers the device's machines) |
| `mesh/deploy-child-duplicate-site` | two entries name one `<invoke>` site |
| `mesh/deploy-child-pooled-parent` | the parent is a pool of sessions, a server pool (`server.instances:`) or a keyed pool (`sessions:`, §14.4), whose sessions would each start a child under the one name |
| `mesh/deploy-child-partitioned` | a `partitions:` entry places the child; a child runs in its parent's process |
| `mesh/deploy-child-unknown-invoke` | the parent's document has no `<invoke type="scxml">` with that id (the fix offers the parent's) |
| `mesh/deploy-child-generated-id` | the `<invoke>` named has no literal `id` |
| `mesh/deploy-child-undeclared` | a deployed machine starts a child that talks to its peers and no entry names the site |

The first five are read off the deployment alone; the last three need the parent's document, and are judged when a machine is generated against the deployment. Without a deployment nothing is refused: the child's peer sends take the route of §19, and a host that answers no router for the child sees them raise `error.execution` in the child. The parent's manifest lists the sites whose child needs a router (`child_mesh_routers`, §19), so a host learns from the build which children it must answer for.

### 21.3 The Router Factory

- A child is given none of its parent's registrations (§19, Registration). The host registers one factory beside them, on the machine it starts (§19, Children's routers; the Interpreter's is `StateMachine::registerChildMeshRouters`).
- The parent asks the factory each time an invocation starts a child (on entry, on a restore, and for the candidate a hybrid `<invoke>` chose) with the invoke's id and the stem of the child's document: empty for a child written inline, the candidate's stem for a hybrid one. It installs the answer on the child before the child initializes, since an `<onentry>` of the child's initial state may already send.
- What the factory answers serves the child's sends to a peer and, where the engine lowers one, its `<invoke type="sce:mesh-rpc">` requests; holds what arrives for the child; and answers, as the factory is asked, for the routers of the children the child starts. A grandchild's router is therefore the one its parent's router answers.
- A factory that answers none, or none registered, leaves the child with no router. Its peer send raises `error.execution` in the child (§19, Errors), and nothing falls back to the parent's router, which would send the child's event under the parent's name.

### 21.4 What Arrives for a Child

- On a generated engine, what arrives for the child waits in its router until the parent drives the child. The parent applies it to the child before the child's macrostep, where it already drains what the child sent it, in the order the router released it, and the child takes it on its external queue.
- On the Interpreter, which runs a child in an event loop of its own, the router raises it on the child's own raiser, which the router is given before the child starts. A raise from the router's own thread while another thread runs the child is posted to the child's inbox and applied at its next macrostep boundary (ARCHITECTURE.md "Engine Threading").
- A peer's event carries the `_event` a top-level machine's does (§10.7): external, origin `mesh://<source>`, the SCXML processor as origin type, and the send id the envelope carried. Each runtime builds it in one place for its machines and its children alike: `mesh_event_metadata` (Rust, Python), `meshEventMetadata` (Kotlin, Swift), `MeshEventMetadata` (Go), and `SCE::Mesh::meshOriginUri` for the generated C++ router.

### 21.5 Lifetime

- The router is told once that the session ended: when the child reached a top-level `<final>`, or when its parent left the invoking state and cancelled it. A child's own children are told first, a grandchild before its parent.
- A state entered again starts a new session of the same machine. The factory is asked again, and a host core attaches what it answers to the endpoint the name already has; the endpoint, its streams and its presence to peers are the host core's, held for as long as its parent's.

### 21.6 Implementations

| Engine | Factory | Applies what arrives | Limits |
|---|---|---|---|
| Rust | `Engine::register_child_mesh_routers` | the generated parent, `apply_mesh_calls` | `sce-rust-mesh` hands its machine's calls through the same `apply_mesh_call` |
| Kotlin | `registerChildMeshRouters` | the runtime, for the child `startInvoke` started | a child run on a coroutine of its own is given its router, but its parent does not drive it, so nothing is applied to it |
| Swift | `registerChildMeshRouters` | the generated parent, `applyMeshCalls`, before the child's macrostep | |
| Go | `RegisterChildMeshRouters` | the generated parent, `ApplyMeshCalls` | |
| Python | `register_child_mesh_routers` | the generated parent, `apply_mesh_calls` | |
| C11 | `sce_host_registry_register_child_mesh_routers`, or the machine's `_register_child_mesh_routers` | the generated parent, `_apply_mesh_calls` | a child of `datamodel="sce-static"` only; the build gives the parent the `sce:mesh` processor when a child needs a router |
| C++ (generated) | `registerChildMeshRouters` | the generated parent, `applyMeshCalls` | a child's `<invoke type="sce:mesh-rpc">` has no invoker and raises `error.execution` |
| Interpreter | `StateMachine::registerChildMeshRouters` | the child's own event loop | the child is built with a dispatcher of its own, which reaches a peer only through `IChildMeshRouter::createTarget` |

## 22. HTTPS Binding

Added by docs/adr/0107 (D2). The binding a machine on a network it does not know uses to reach a server machine: every exchange is one HTTP request the client makes and its response, so a client behind an explicit proxy, behind a proxy that inspects TLS, or on a network that passes nothing but HTTPS reaches its server as long as its platform can make an HTTPS request. It is defined on HTTP semantics (RFC 9110) and not on one version of HTTP, so HTTP/1.1, HTTP/2 and HTTP/3 carry it unchanged. It complements §18 and §20 and replaces neither: a server's send waits for the client's next exchange, or for the one the client holds open, rather than being pushed down a connection that stays up.

Two cores carry it: the host core (`sce-rust-mesh`, client and server) and the generated C++ `TransportRouter` (the client side, as an arm that takes its adapter from the host). The §10.4.2 registry therefore lists `https` as served by both, and each emitter accepts it; the host cores other than Rust's have no adapter for it yet and refuse it as §19 says. What this section fixes is the wire and the port, so that any client and any server of it interoperate, and any HTTP stack can carry it.

A binding names it as `transport: https`. The side that posts the exchanges carries `url`; the side that keeps the mailbox carries `listen`; which side dials is read from which of the two the binding has, as §18 reads it from `url`, and a binding with both or neither is refused at deploy validation. Both sides carry `authenticator` (§22.5). The keys and their defaults:

| Side | Key | Meaning | Default |
|---|---|---|---|
| dialing | `url` | `https://<host>[:<port>][<base>]`, before the §22.1 path, with no query or fragment; `http://` only for a loopback host | required |
| dialing | `authenticator` | `bearer`, `install`, `mtls` or `key` (§22.5) | required |
| dialing | `hold_ms` | how long a poll asks the server to hold it while the mailbox is empty | 25000 |
| dialing | `verify` | the trust set of the client's host every `200` is verified under (§22.9) | none: a `200` is taken as it comes |
| dialing | the retry keys every binding spells | §10.10; a request that failed is sent again under them (§22.4) | none |
| accepting | `listen` | `<host>:<port>` the server accepts on | required |
| accepting | `authenticator` | as on the dialing side; a binding without one is refused | required |
| accepting | `max_hold_ms` | the longest an exchange is held | 30000 |
| accepting | `max_body_bytes` | the largest request body taken in | 1048576 |
| accepting | `absence_ms` | how long a client may go without an exchange and stay ready (§22.4) | 120000 |
| accepting | `mailbox` | how many envelopes wait for the client at most (§22.3) | 1024 |
| accepting | `max_clients` | how many client entries the server holds in memory; an exchange for a name past it is answered `503` (§22.4) | 100000 |
| accepting | `max_response_bytes` | the most mailbox bytes one response carries; the rest go at the next exchange (§22.3) | `max_body_bytes` |
| accepting | `rate` | the edge's limiters (§22.4): `none`, or a map of `address`, `client`, `failed_auth` and `new_names`, each `{ interval_ms, burst }` or `none` and each at its default when left out, and `max_tracked` | §22.4 |
| accepting | `trusted_proxies` | CIDR blocks whose connections name the client's address in `Forwarded` (RFC 7239) (§22.4) | none |
| accepting | `sign` | the `sign` key of the server's host every `200` is signed with, by its id (§22.9) | none: nothing is signed |
| accepting | `max_skew_ms` | how far a signed request's `created` may lie from the server's clock, beside `authenticator: key` only (§22.9) | 300000 |
| accepting | `fresh_ms` | the freshness step a signed request of an instance signs a value of, on the binding of an open machine beside `authenticator: key` only, where it is required (§22.9) | none: required where it is read |
| both | `receipt` | `transport`, or `durable`: the client's mailbox is a durable outbox in the server's store, and the client acknowledges only what a checkpoint of its own holds (§10.11, §22.3) | `transport` |
| accepting | `retain_ms` | how long an outbox entry is kept unless the client acknowledges it, beside `receipt: durable` only and at least `absence_ms` (§22.3) | 2592000000 (thirty days) |
| accepting | `blobs` | what a client holds of the blobs of the server's store and how it carries them (ADR 0153, D4, D6 and D7; §22.10), on a binding of a machine that holds references to blobs only, where it is required: `grant_ms`, how long a client's grant of a blob stands from when it was given or last named in an exchange; `blob_timeout_ms`, how long one upload or download may take; `blob_streams`, how many are carried at once; and, exactly where the machine takes an event that holds a reference, `uploads: { client_blobs, client_blob_bytes, new_blobs }`, the blobs and the bytes one client may hold and the limiter of its uploads | none: required where it is read |

How to run a server of this binding (these keys and the server's own bounds, the session store behind a keyed pool and what a restart does, a standby process under the lease and the fence, the clients' trust store and proxies, backups, and a stuck session told from an idle one) is `docs/SCE_SERVER_DEPLOY.md`.

What the cores route over it is what they route over §18: a `<send>` and its delivery (`FireForget`) and a request with its reply (`RequestReply`); a pattern that needs a subscription or a field is refused at build time.

### 22.1 Exchange and Peer Identity

- Only the client opens an exchange. It POSTs to `<base>/sce-mesh/<version>/<client>`, where `<client>` is its machine name, the `source` its envelopes carry, and `<version>` the version of this binding it speaks: §18.1's path and versions, with §18.1's rule that a name a path segment cannot carry as it stands cannot use this binding. The host core's clients post under `2` (`framed`), the generated C++ client under `1` (`bare`), whose causal answers go to the machine its binding targets and to no relay; a server serves both, each exchange in the version of its own path, and answers `404` to a version it does not speak (§22.4), so a client of version `2` is refused by a server of version `1` rather than read by it. The server never dials, because a client on an unknown network has no address to dial.
- The server learns the client's name from the path and nothing else; the client knows the server's from its own binding. Neither sends a name in-band, and who may claim a name is §22.5.
- The name the path and the authenticator prove is the `source` of every envelope the exchange carries. One a client posts naming another machine is dropped before the server's core keeps anything of it, its window and its reply cache included, and before a machine is told (§10.9 invariant 10); a client of a keyed pool (§14.4) is therefore never taken for another, whatever field its key is read from. A client likewise drops an envelope of a response whose `source` is not its server's. A causal binding is the exception (§10.12).
- A request carries `Content-Type: application/cbor-seq`, `Sce-Mesh-Ack: <n>` and `Sce-Mesh-Epoch: <incarnation>` (§22.3; the incarnation is absent before the client's first `200`), `Sce-Mesh-Hold-Ms: <ms>` (§22.3; `0` or absent answers at once) and the credential of §22.5. A client that verifies or signs (§22.9) carries `Sce-Mesh-Nonce` too, and a signed request its signature's fields. A request that carries an envelope says `Sce-Mesh-Partial: 1` where its client goes on without some of what it carried (§22.3; amended by ADR 0248, the amendment of 2026-12-28 to decision D5). A request whose `Sce-Mesh-Ack` or `Sce-Mesh-Hold-Ms` is not a number, whose `Sce-Mesh-Epoch` is not 32 lowercase hexadecimal digits, whose `Sce-Mesh-Partial` has another value, or that says it and carries more than 1024 envelopes, is answered `400`.
- **An instance of an open machine** (amended by ADR 0113, decisions D2 and D4) posts to `<base>/sce-mesh/<version>/<machine>/<instance>`, `<version>` the version of this binding it speaks as the first item says, the pair its authenticator proves (§22.5, §10.9 invariant 11). Its first exchange is a join: it names no incarnation, carries nothing and asks for no hold, and carries `Sce-Mesh-Nonce` whatever the binding, the same nonce while a join is repeated, and `Sce-Mesh-Joining: proof` when a proof of a person follows (ADR 0116, D2), or `fresh-proof` when one of a new authentication does (ADR 0117, the amendment of 2026-12-27). Every other exchange names the incarnation it is made under in `If-Match`, as a strong entity tag (`"<incarnation>"`, RFC 9110 section 8.8.3), and carries the instance's low-water mark in `Sce-Mesh-Mark` (§22.3). An `If-Match` that is not one strong tag, a mark absent or not a number beside it, a join without a nonce, or a `Sce-Mesh-Joining` of another value is answered `400`.
- `http://` without TLS is for a loopback test only.

### 22.2 Framing

- A request body is zero or more messages of the exchange's version, one after another: a CBOR sequence (RFC 8742), media type `application/cbor-seq`. Under `bare` each is an envelope, its CBOR bytes (§7.5); under `framed` each is a link frame (§18.2, §13), which names the member of a group the server, the group's relay, forwards its envelope to alone, or none. An empty body is a poll.
- A response body is the same, in the version of the request it answers, and the response carries `Sce-Mesh-First: <n>`, the mailbox number of its first envelope; the others follow it in order. Under `framed` an entry the server's machine sent to one member of the group a client realises (a client that is a relay) leaves in a frame that names that member; the server refuses such an entry for a client that does not post under `framed`, whose responses have no place for the member. `max_response_bytes` counts the messages as written. The header is absent when the body is empty. Every `200` carries `Sce-Mesh-Epoch: <incarnation>`, the incarnation of the mailbox its numbers count in (§22.3), body or none; a client takes nothing of a `200` without it.
- A receiver splits a body by reading one CBOR data item after another, and reads each as §18.2 reads a message of the version. Bytes from which no item can be read are handed to the core as one last envelope, which it reports as §16.7 row 4 (`codec: "cbor"`); the exchange is still taken in, and nothing is dropped unseen. A relay over this binding is a server whose host forwards what each member posts, through the server's mailboxes, by §18.2's rule.

### 22.3 Mailbox, Acknowledgement and Hold

- **What the server holds for a client.** Everything the server machine sends the client, replies included, goes to the client's mailbox: a queue in arrival order, bounded by `mailbox`, whose envelopes are numbered 1, 2, 3 and on, per client. A send that finds the mailbox full is dropped as §16.7 row 9 (`backpressureDrop`, `queue_depth` the bound), as a full §10.10 buffer drops one.
- **A durable client's mailbox is its outbox** (amended by ADR 0109, decision D10). Under `receipt: durable` the mailbox is the client's outbox in the server's session store, appended to by the write that keeps the checkpoint of the session that sent the envelope, and what the server holds in memory is a cache of it, which an append fills and which wakes a held exchange. The outbox numbers in its own incarnation, opened at the client's first exchange (or the first append) and kept by the store, so a restart keeps the incarnation and the numbering; an acknowledgement deletes what it covers in the store. `mailbox` is the durable window of §10.11: a send that would make the outbox and what is produced for it and not yet appended hold more is refused at admit as §16.7 row 9, and nothing accepted is dropped. An entry older than `retain_ms` expires and is told to the session that sent it as row 15. An outbox that holds nothing and that nothing touched for `retain_ms` is let go, and the next exchange opens one in a new incarnation, which the client follows as below.
- **An exchange**, on the server, in this order: refuse it if §22.4 says so; drop from the mailbox every envelope numbered at or below `Sce-Mesh-Ack` when the request's `Sce-Mesh-Epoch` is the mailbox's incarnation; take in the request's envelopes and run the macrosteps they cause; then answer with what the mailbox holds, every envelope numbered above the acknowledgement. While the mailbox holds nothing the exchange is held, for at most the smaller of `Sce-Mesh-Hold-Ms` and `max_hold_ms`, and answered as soon as an envelope arrives: long polling, so a server's send reaches a waiting client without a second channel, and an exchange's own request is answered with the replies its macrosteps made.
- **An exchange may be taken in part** (amended by ADR 0248, the amendment of 2026-12-28 to decision D5). To a client that says it goes on without some of what it carried (`Sce-Mesh-Partial: 1`), the server names in its `200` the envelopes it did not take in, and by that takes in all the others: `Sce-Mesh-Untaken`, the places of the envelopes in the request's body, the first of them 0, as ranges in ascending order joined by commas, and after `;after=` the milliseconds to wait before they are carried again (`0-2,5;after=1000`). It names an envelope no session took in for what passes by itself (§14.4): another process holds its key, or a bound turned it away. Where the store was away, or a session lost what it had taken in, the exchange is answered `503` whole, as every exchange of a client that does not say it is. The client carries what was named again once the wait is over, before what is new, in the order it was transmitted, and meanwhile carries what is new without it; envelopes to one session that need an order have it by `ordering:` (§10.6), as they do beside a send that failed. It keeps at most 1024 envelopes so and, of an instance, carries none numbered 1024 or more past the lowest of them, since its low-water mark stands at that one and the server keeps a record of each request past it. At the bound it carries nothing new until the server takes one in or one is past its deadline (§22.4); what is new waits, and nothing is lost or told for it. A field that cannot be read, or that names a place the request did not have, says of nothing that it was taken in: what the request carried is handed back as not sent (§22.4).
- **At least once, effect once.** An envelope leaves the mailbox only when a later request acknowledges it, so what a lost response carried is carried again; the client's §10.5 window drops what it already took in.
- **A response carries at most `max_response_bytes`** of the mailbox (amended by ADR 0109, decision D1): the oldest envelopes that fit, and always the first, so an envelope larger than the bound still leaves, alone; the rest go at the next exchange, numbered as they were.
- **A response carries what each subscription it names is owed, after the mailbox** (amended by ADR 0152, decisions D3 to D5 and D7). An instance's request names every subscription it holds, each with its cursor (`valueSubscribe`); the server judges each in its store under the instance's incarnation, its audience and `max_subscriptions`, and keeps nothing of the client in memory but what its held exchanges wait for and which subscriptions none of them has named. The value envelopes follow the mailbox's in the same `max_response_bytes`, numbered by nothing: the sessions in turn, each read at one version, a reset's page that is not its last alone and its last with the unit, the unit moving every whole subscription of the session, and always the first part, so a large one still leaves. A change a write keeps wakes the held exchange of each client whose cursor is below it. An exchange that would be held and leaves out a subscription its client made beside it is answered at once, once for each subscription made, so that the client's next one names all it holds (amended 2026-12-28; ADR 0152 D5). The server answers a subscribe only over a binding that signs (`valueEnd` `notSigned` otherwise).
- **A reference to a blob crosses by a handle of the client's own** (amended by ADR 0153, decisions D3 and D4). Where an envelope or a value's row names a blob of the server's store (`sce:std/host/blob_ref`), its `handle` is the one the client asks for the blob by, its `size` and `sha256` are the store's, and the store holds the client's grant before the response leaves. The grant stands `blobs.grant_ms` from when it was given or last named in an exchange, with `retain_ms` added under `receipt: durable`, where the outbox may keep the envelope that long. What a client sends names a blob by that handle too. One it does not hold, another client's among them, names nothing: the machine is not told of the event, a request is answered `InvalidArgument` with `unknown_blob`, whether or not the store has such a blob, and an event that nobody answers is dropped and told to the server's host.
- **A client entry that holds nothing is removed** (amended by ADR 0109, decision D1). The server keeps an entry per client: its mailbox, its readiness, its exchanges in flight. One whose mailbox is empty, with no exchange in flight and not ready (absent past `absence_ms`, §22.4), holds nothing the server owes the client and is removed, so a name that makes one exchange and goes away costs nothing once it is absent. The mailbox of an entry made again starts empty, so it draws an incarnation of its own (below): the incarnation is the mailbox's, not the server's.
- **Incarnation and numbering across a restart.** A mailbox numbers in an incarnation: 16 bytes the server draws from the operating system's random source when its mailbox state starts empty, written as 32 lowercase hexadecimal digits and named on every `200` (`Sce-Mesh-Epoch`). A mailbox whose entry was removed and made again starts empty and draws a new one, as does every mailbox of a server that starts again with its mailboxes empty, each numbering from 1 again; one that restores its mailboxes (their entries and their numbers) keeps theirs. A request names the incarnation its acknowledgement counts in, and the server drops what it acknowledges only when that is the mailbox's own: an acknowledgement of another incarnation, or of none, counts in a numbering the mailbox does not hold and drops nothing. The client keeps the incarnation of the last `200` it took in. A response of that incarnation is taken above the client's acknowledgement. A response of another incarnation, which the request was not sent in either, is a mailbox that numbers anew: the client's acknowledgement starts over at 0 in it, so all of the response is new to the client and the acknowledgement follows its numbers. A response of the incarnation the request was sent in, when the client has since taken in one of a newer incarnation (its other exchange's), is handed on above the request's acknowledgement, the §10.5 window dropping what reached the core before, and leaves the client's acknowledgement in the newer incarnation.
- **An instance's membership is offered, confirmed, leased and fenced** (amended by ADR 0113, decision D4; docs/formal/OpenInstances.tla). Before anything of an instance's exchange is taken in, its acknowledgement included, the server judges its membership in its store. A join is answered `200` with the incarnation the store draws as its `ETag`, the same one again for a join repeated with its nonce while the offer stands, and takes nothing else in. The first exchange that names the offer, an empty poll included, confirms it, making the instance a member under it in one write that ends the incarnation it had before; a join that arrives late only offers, so it puts no live member out (the three-way handshake, RFC 9293 section 3.5). Each exchange renews the member's lease, `lease_ms` once a session kept a message of it and `provisional_ms` before, as an offer lives `provisional_ms` (or `login_ms` when it waits for a proof, ADR 0116). An exchange under an incarnation the store does not hold is fenced (§22.4). The client takes an offer only as the answer to the join it waits on, makes every exchange under it, and carries as its mark the lowest number of what it carried that no `200` it took covered, or of what waits to be carried: a `200` answers only what the server's durable checkpoint holds, whose answer it keeps, so the mark passes nothing whose answer is lost.
- **An instance's outbox** (amended by ADR 0113, decision D4). Under `receipt: durable` each instance has an outbox of its own (§10.11), opened at its first exchange under a confirmed incarnation, and ended with its membership: what it still owes is let go and told to its senders as row 15, and the next incarnation's exchange opens one anew, which the client follows as a mailbox that numbers anew. Under `receipt: transport` the instance's mailbox in the server's memory ends when an exchange of a later incarnation is admitted, or an envelope written for one is put in it, and refuses for good an envelope written for an earlier one, which its session is told as row 2 (row 3 under a retry policy). An exchange that carries envelopes or values is judged once more after they were read, since one held for long may have outlived its incarnation: it is then fenced (§22.4), and what was read, which may be the next incarnation's, is not given to it (amended 2026-12-27; ADR 0116 D1). Outbox and mailbox alike take what is sent to an instance that may act for a person only while the one its address was given for stands there, the outbox by the member the store holds, the mailbox by whom an exchange or a confirmation last told it of; one it was told nobody of takes only what answers the incarnation itself (amended 2026-12-28; ADR 0116, §10.7).
- **The client's exchanges.** A client keeps at most two exchanges in flight: one held poll, which carries nothing, and one that carries what the core transmitted as soon as it was transmitted, asking for no hold. Each acknowledges the highest number the client has handed to its core; an envelope whose number the other exchange's response already handed on is passed over.

### 22.4 Status Codes, Readiness and Faults

Each status is of one class, which says what becomes of what the request carried; `tests/mesh/https_status_classes.json` holds the class of each, and every client that speaks the binding is held to it (amended by ADR 0181, decision D13). A status the server answers about the request itself is final, since the same request sent again does not change it; one that says the request may be taken later sends it again.

| Status | Meaning | What the client does |
|---|---|---|
| `200` | taken in, as §22.3 says, but what `Sce-Mesh-Untaken` names | takes the response in, and carries what was named again after the wait it asks (§22.3) |
| `408`, `421`, `425`, `500`, `502`, `504`, and `506` to `599` | the same request may be taken later: it timed out at the server (RFC 9110 section 15.5.9; `body_timeout` below), reached a server that cannot answer for the origin (15.5.20), came before the handshake was whole (RFC 8470 section 5.2), or met a server or a gateway that failed (15.6.1, 15.6.3, 15.6.5); a 5xx RFC 9110 does not name is read as `500` (section 15) | the request's envelopes are handed back as not sent, each with its attempts: under the binding's retry policy sent again and at worst row 3 (`deliveryExhausted`), row 2 (`sendFailed`) without one |
| `401` | the authenticator refused the credential; the response names the scheme in `WWW-Authenticate` (RFC 9110 section 15.5.2) | a refusal under `sign:` that gives a fresh value is §22.9's. Otherwise what the request carried is sent once more, after the client's backoff, under the credential as it then stands, that send counted as a failed attempt; an envelope refused again is as `404` |
| `413` | the body is larger than `max_body_bytes` (RFC 9110 section 15.5.14) | a request of more than one envelope sends each again alone, at once; one envelope alone is as `404` |
| `429`, `503` | the server sheds load, for this client (`429`) or for all (`503`), with `Retry-After` (RFC 6585 section 4; RFC 9110 section 15.6.4) | waits at least what `Retry-After` asks (delay-seconds or an HTTP date), then sends what the request carried again; neither a failure nor a lost server |
| `412` | the exchange of an instance of an open machine named an incarnation the server does not hold, or its session found it ended as it ran (amended by ADR 0113, decision D4): nothing of it was taken in (RFC 9110 section 15.5.13). Signed under `sign:` as a `200` is, over its status and the request it answers, that request's incarnation included (§22.9) | ends each request still waiting on the server that left with an unknown outcome (§16.7 row 20), tells its core every envelope the server had not acknowledged, carries none of it again, and joins anew; a fence of an incarnation it left already changes nothing, and one that does not verify under `verify:` is row 19; outside an instance, as `404` |
| `404`, and any other | a version the server does not speak, or a name it has no binding for (§18.1); `400` for a binding header that is not a number, `405` for a method the resource does not take, named in `Allow` (`POST`, and `DELETE` for an instance of an open machine, below), `415` for a body of another media type, `501` and `505`, a 1xx, a 2xx other than `200`, a 3xx (the client follows no redirect), or any other status a server or an intermediary answers: the server's answer about the request, which the same request sent again does not change (RFC 9110 section 15.5; a 4xx it does not name is read as `400`, section 15) | the request's envelopes are given up at once, each with its attempts and the refused send counted: row 3 under the retry policy, row 2 without one |

- **An instance leaves** (amended by ADR 0117, the amendment of 2026-12-27). An instance of an open machine gives its incarnation up with `DELETE` on the resource it posts to, with the headers of an exchange, `If-Match` among them, and no body: it is authenticated, held to the rates and signed (§22.9) as an exchange is, and nothing else it says is acted on. The server ends the incarnation named, and no other, whether the instance is a member under it or was only offered it: a member ends as one whose lease ran out does: from the answer on it stands under the incarnation no more, so each of its requests is fenced `412`, an exchange still held carries nothing, and its place is free, while its sessions are told and its outbox is let go of by the server's next sweep of its members (docs/SCE_SERVER_DEPLOY.md section 2.5 says how soon); and an offer is withdrawn, so that an exchange that would have confirmed it is fenced `412`. The answer is `200` where the server held either and `412` where it held neither, as a leave repeated finds it; both are signed under `sign:` as §22.9 says. A client needs neither: a leave that is lost leaves the member to its lease. A listed client has no incarnation, and a server from before this amendment knows no leave: both answer `405`.
- **A failure at the transport** (no connection, a TLS handshake that failed, a proxy that refused the tunnel, an exchange past its bound, a connection that closed before the response was whole) hands the request's envelopes back to the core as not sent: §16.7 row 2 (`sendFailed`), or under the binding's retry policy sent again and at worst row 3 (`deliveryExhausted`). Each envelope a failure, or a status that says the request may be taken later, hands back comes back with the attempts the core transmitted it with, and the core counts the failure on from them, so a send its server keeps refusing is given up after the policy's last retry (amended by ADR 0181, decision D12). The server may have taken them in before the response was lost; a copy sent again is dropped by its §10.5 window, and what its machine answered waits in the mailbox for the next exchange.
- **A request past its deadline is withdrawn** (amended by ADR 0248, the amendment of 2026-12-28 to decision D5). Before each exchange that would carry a request with a `deadline_unix_ms` the client reads its clock, and what is at or past its deadline is carried by no exchange any more: held until acknowledged (§10.11) it is held no more, an instance's low-water mark passes it, and its requester is answered with the deadline's own error (`deadlineExceeded`, §9.5) once, whichever of the client and the requester's own timer comes to the moment first. Whether a copy carried before took effect is not known, as of any request its deadline ended. A deadline that passes while an exchange is under way does not stop it.
- **Readiness** (§10.10). The client is ready toward the server from the first exchange answered `200` until an exchange fails at the transport, then ready again at the next `200`; a refusal the server answered does not end readiness, since the server is there. The server holds a client ready from an exchange it took in while the gap since the client's last exchange stays under `absence_ms`, an exchange still in flight counting as presence; a client absent longer is §16.7 row 1 (`transportUnavailable`) once per ready-to-not-ready edge, and its mailbox stays.
- **A failed exchange interrupts the link and loses nothing.** The end of readiness holds back what the client's core sends (§10.10) and is §16.7 row 1 once per edge, and that is all it is: the server keeps the reply to a request the client waits on (§9.5) in the client's mailbox, and a later exchange carries it (§22.3), so the request waits for that reply, its deadline or its cancel, and a failed exchange is never row 5. The link is lost, and each request still waiting on it row 5 (`invokeChildLost`), only when the client stops, since it then takes nothing in.
- **A new incarnation asks again.** A response whose incarnation replaces the one the client knew (§22.3) says the mailbox, and any reply it held, is gone. The client's core then sends each request still waiting on the server again, as it was written and so under its own ids: the server's §10.5 window answers a copy of one it took with the reply the first copy produced, drops one it is still handling, and takes one it never saw as new, so the request is answered once either way. A request a checkpoint not yet durable still holds (§10.11) has not left, and leaves with that checkpoint. The first incarnation a client learns replaces none.
- **An instance past the bound is shed** (amended by ADR 0113, decision D6). An exchange that would confirm an offer while as many members stand as `max_instances` allows, or whose envelope a session would bind past its own bound, is answered `503` with `Retry-After`, as load shed; no member that stands is put out for it.
- **A proof of a person is refused, or not judged** (amended by ADR 0116, decision D8). An exchange that names an offer waiting for a proof, and carries none or one the host's port refused, is answered `401` with `WWW-Authenticate: SCE-Signature error="invalid_proof"`. A proof that is good and of an older authentication than was asked for, one from before the offer where the join said `fresh-proof` or where it is past the oldest age the server takes, is answered `error="not_fresh"` in its place (ADR 0117, the amendment of 2026-12-27): the client joins or signs its person in again, and the provider has to ask them. One whose proof the port could not judge, since the identity provider it asks did not answer, is answered `503` with `Retry-After`, as load shed: that is no judgement of the proof. Either way nobody is bound, and the offer stands until `login_ms` for a proof judged good. An offer is good for 5 judgements (ADR 0116, the amendment of 2026-12-27), each counted in the server's store before it is made; the exchange that carries a proof past them ends the offer and is answered `412`, as one under any incarnation that does not stand, and the client joins again. An exchange that carries a proof is judged by the store first, so one repeated under the incarnation it confirmed is answered `200` and its proof is not judged again; a proof that is a JSON object is no envelope then either. Where the deployment requires a proof of every instance, a join that announces none is answered `401` with `error="proof_required"` and is offered nothing, and an exchange under an incarnation that acts for nobody is fenced, `412`. Why a proof was refused or not judged is told to no client; the server counts it (docs/SCE_SERVER_DEPLOY.md section 10.1).
- **What a person signs in with** (amended by ADR 0116, the amendment of 2026-12-27). `GET <base_path>/sce-mesh/login/<machine>`, `<machine>` an open machine whose instances act for people, is answered `200` with `application/json`: `authorization_endpoint`, the address a page sends the person to, and `parameters`, an object of the texts it sends beside its own `nonce` (the text of the offer's challenge), `state` and `code_challenge`. Three members more say what comes after (ADR 0117, the amendment of 2026-12-27): `offer_ms`, how long the offer waits for the proof, `person_ms`, how long the person then stands, and `logout`, the address that signs the person out at the provider as a page goes there, or `null` where the provider publishes none. It takes no credential and holds no secret; it is held to the rate of its address and to `max_exchanges`. `404` for a machine whose server keeps no people or whose port knows no such address, `405` for another method, `503` with `Retry-After` while the identity provider has not said what it publishes.
- After a failure the client polls again on its own backoff (250 ms doubling to 30 s by default).

**What a client may cost the server is bounded** (amended by ADR 0109, decisions D1 and D2):

- **Entries and connections.** At most `max_clients` client entries are held; an exchange for a name past it is answered `503` with `Retry-After`. The server's own settings, not keys of the binding, bound its connections: a connection past `max_connections` (default 20000), or past `max_connections_per_address` from one address (default 64; an IPv4 address, an IPv6 /64), is closed at accept, a trusted proxy's connections counting toward the first alone; one whose TLS handshake takes longer than `handshake_timeout` (10 s), or whose request head takes longer than `header_timeout` (10 s), is closed; and an exchange whose body takes longer than `body_timeout` (30 s) is answered `408`, which the client sends again under its retry policy (amended by ADR 0181, decision D13).
- **Rate, by the standard library's GCRA.** Every limit of the edge is judged by `sce:std/rate/gcra_admit`, generated into the host core as the §10.5 rules are, so a document's rate limit and the edge's are one algorithm. Four limiters, each `{ interval_ms, burst }`: `address`, every exchange keyed by the remote address before it is authenticated (default 100 a second, burst 200: `interval_ms: 10, burst: 200`); `client`, every exchange that authenticated, keyed by the name (20 a second, burst 40); `failed_auth`, each `401`, keyed both by the name and by the address, and while either is refused an exchange of that key is answered `429` without running the authenticator, so a guess costs the guesser the rate and the server no check (10 a minute, burst 10); `new_names`, each name the `install` or the `key` authenticator takes for the first time, a join of an instance whose name nobody holds among them (§22.5), keyed by the address (20 an hour, burst 20). Every limiter is on unless the binding writes `rate: none`, and each may be turned off alone with `none`. A refusal is `429` with `Retry-After`, the limiter's wait rounded up to a second.
- **The remote address behind a proxy.** Only a connection from an address in `trusted_proxies` has its client's address read from `Forwarded` (RFC 7239): the rightmost address it names that is not itself a trusted proxy. A node that names no address (`unknown`, an obfuscated name) ends the walk at the trusted hop that named it.
- **Bounded state.** Each limiter tracks at most `rate.max_tracked` keys (default 100000); to make room it drops the key whose arrival time is earliest, which is a fresh limiter (its arrival time at or before now) whenever one is held, and the oldest otherwise. A restart starts every limiter fresh. The bindings on one address are served under the stricter of each limiter and the proxies every one of them trusts.
- **Build-time checks.** `max_clients` is a positive integer that fits 32 bits, `max_response_bytes` a positive integer, a limiter's `interval_ms` and `burst` positive (the burst 32 bits) with their product at most a quarter of the 64-bit millisecond range, `max_tracked` positive, and every `trusted_proxies` entry an IPv4 or IPv6 address with an optional prefix no wider than the address; each is refused as `mesh/topology-invalid-binding-field` naming the key, and so is any of them on the dialing side. So is a `retain_ms` that is no positive integer, that is shorter than the binding's `absence_ms`, or that stands on a binding whose receipt is not `durable` (amended by ADR 0109, decision D10).

**An orderly stop** (amended by ADR 0109, decision D10). A server told to stop (`HttpsServer::stop`) accepts no connection more, answers every new exchange `503` with `Retry-After`, as load shed, so that the client sends what it carried again to the server that serves next, and answers every held exchange at once with what its mailbox holds; it then waits for the exchanges in flight to end. Its host then stops its pool (§14.4), which saves every session as a clean checkpoint.

### 22.5 Authentication

A mailbox is read only by the name that owns it, so a binding of this transport requires an authenticator, chosen per deployment with `authenticator:`; a binding without one is refused at deploy validation. The four (`key` amended by ADR 0109, decision D9):

- **`bearer`**: `Authorization: Bearer <token>`, a token the server's host issued and verifies against the name.
- **`install`**: the client draws a 256-bit secret from the operating system's random source at its first run, keeps it, and sends `Authorization: SCE-Install <secret>`, the secret in base64url (RFC 4648 section 5) without padding; a server reads it with or without. The server pins the name to the secret's SHA-256 at the first exchange it answers `200` and refuses any other secret for the name with `401` from then on: trust on first use, the rule of SSH host keys. The pins are the server host's to keep; a server that keeps them in memory pins again after a restart. This is the authenticator of a public server with anonymous clients, whose application decides what a name may do from what the client proves in its payloads.
- **`mtls`**: a TLS client certificate, which the server's TLS requires and verifies against the deployment's client authorities, and which the server's host checks names the client. No header is sent.
- **`key`**: the client's host generates an Ed25519 key pair once and keeps it, and every request is signed by it (§22.9); the key travels in `Sce-Mesh-Key`, and no `Authorization` is sent. The server pins the name to the public key at the first exchange it answers `200`, as `install` pins a secret, or takes only a key its host registered for the name in the credential store, and refuses a request signed by another key, or created further than `max_skew_ms` from its clock, with `401`. A pin of this authenticator is the key's `COSE_Key`, which names its algorithm, so it is never read as an installation digest. Unlike a bearer token or an installation secret, nothing an inspecting proxy reads lets it act as the client.

**An instance's name** (amended by ADR 0113, decisions D1 and D4). What the authenticator proves of an instance of an open machine is the pair `<machine>/<instance>` its path names: a credential is issued or registered for the pair, and rotates under it. Where a server takes a name for whoever brought it first (`install`, and `key` on first use), an instance's name is pinned to nothing: what its join brought, the key or the digest of the secret, is kept with the offer and with the member the offer became, a join or an exchange that brings another is answered `401` while either stands, and the name is free again once neither does (amended 2026-12-27). Under the `key` authenticator every field the binding defines and a party acts on is a row of the table of §22.9, so a request signs `if-match` and `sce-mesh-mark` and a response `etag`, and the fence's `412` is signed as a `200` is.

**The credential store.** Amended by ADR 0109, decision D3. A server keeps what proves a name in a durable store, each credential as the SHA-256 of its secret and never the secret: the pins of `install`, a name to the digest of its secret, and the tokens of `bearer`, each the digest of its text with the name it proves, the moment it was issued, its expiry and whether it is revoked. The reference store is the session store's file (`sce-rust-session-store`, `SqliteStore`), so a restart keeps every pin and token; a store in memory (`MemoryCredentials`) keeps them for the life of the process. A pin is removed (`unpin`) so that a client that lost its secret claims its name again. The reference `bearer` check (`StoredTokens`) reads the same store: a token is `sce1.` followed by the base64url, without padding, of 32 bytes; a presented token is digested and looked up by its digest, its name compared with the name the path claims, and a token that is expired or revoked is answered `401`. A document issues and revokes tokens through its host (docs/SCE_HOST_FEATURES.md, section 14), whose store the server reads. A store that cannot be read is answered as load shed is, `503` with `Retry-After`, since the client is not at fault. Every comparison of a secret or a digest, a pin, a token's name, a tag, is made in time that does not depend on where the two differ, by one helper of each language (`sce_rust_crypto::equal::same_secret` on `subtle`; `CoseCrypto::sameSecret` on `sodium_memcmp`).

**The person behind an instance.** Amended by ADR 0116 (D1, D2 and D7). None of the four proves a person: each proves a client's name. Under `key`, a join that says a proof follows binds a person to the incarnation the server offers, by a proof of an identity provider bound to the offer and the instance's key (the challenge is computed from the server machine, the instance, the key's thumbprint and the offered incarnation), judged by the host's port and kept by the one write that confirms the offer; no later exchange carries a proof or a token. What a machine reads of the person, and what the journal and the audit log record of who acted, come from that delegation (§10.9, invariant 12). So does the tag by which the address of the instance says for whom it is good (§10.7, amended 2026-12-28).

### 22.6 Port, Adapters and Platform Policy

The binding is three layers, and the dependency points from the adapter to the port, never from SCE to a network library:

- **The semantics** of §22.1 to §22.5, which are SCE's and the same in every language.
- **The port**: one public contract that carries a single exchange at the level of HTTP semantics. A request is a URL, its headers, its body and a bound on the wait; the answer is a response (a status, its headers, its body), whatever the status, or a failure of a named kind: `Connect`, `Tls`, `Proxy`, `Timeout`, or `Other` with words. In Rust it is the trait `sce_rust_mesh::https::HttpsTransport` (`fn exchange(&self, request: HttpsRequest) -> Result<HttpsResponse, HttpsFailure>`), in C++ the interface `SCE::Mesh::HttpsTransport` with the same members, as the standard host's `SCE::Transport` and the Zenoh binding's `ZenohClient` (§20.4) are. An adapter blocks until the exchange ends and takes concurrent calls, since a client has two exchanges in flight (§22.3).
- **The adapters**: any implementation of the port, SCE's or the embedding's. A program that has an HTTP stack of its own implements the port on it and links none of SCE's, so it brings no second TLS library and its own proxy and trust configuration applies. The binding's core links none of them.

Amended by ADR 0117 (D1, D2). The port is the native shell's. What the client decides is its core's (`client_core`), which takes what happened and answers what to do, with no thread, lock or clock; the native shell carries each exchange the core asks for through the port on threads of its own, so an embedding that implements the port does not move. A page's shell, whose main thread may not block, carries the same core's effects with `fetch` and implements no adapter of this port (§22.8). The bytes of a blob go by a second port, `BlobTransport`, which an adapter implements where its program moves blobs (amended by ADR 0153, D6; §22.10).

**Platform policy.** Every adapter takes its platform's network policy. It believes the authorities the operating system believes, so a network that inspects TLS with its own authority is honoured where the user's machine trusts that authority and refused where it does not, as `Tls`. It reaches the server through the proxy the platform's settings name, at least `HTTPS_PROXY`, `https_proxy` and `NO_PROXY`, tunnelling with `CONNECT`, and reports a refused tunnel as `Proxy`. A server key pin is not a key of this version of the binding.

**Reference adapters** use the platform's HTTP stack, and where a platform has none, its de facto system client, because only a platform's stack follows its policy completely (an automatic proxy configuration script, WPAD, a certificate an administrator deploys). Each is a separate, optional target whose libraries are found, not vendored.

| Platform | Reference adapter | Where |
|---|---|---|
| Rust, every OS | hyper over rustls, `rustls-platform-verifier` for the operating system's trust, hyper-util's proxy matcher for the proxy variables and the system's own settings on macOS and Windows; HTTP/2 when the server offers it | `sce_rust_mesh::https::adapter::HyperTransport`, feature `https` |
| Linux | the system's libcurl: the distribution's CA bundle and TLS library, the proxy variables, `CONNECT`, HTTP/2 | the C++ client, docs/adr/0107 step 8 |
| Windows | WinHTTP: the Windows certificate store, the system's proxy configuration with its script and WPAD | the C++ client, docs/adr/0107 step 8 |
| Apple | URLSession | the step that brings the binding to the Swift host core |
| Android | the platform's HTTP stack | the step that brings the binding to the Kotlin host core |

The Rust adapter runs its own runtime and is called from threads that are not a tokio runtime's. On Android the host initialises `rustls-platform-verifier` with the application's context before the first exchange, and an additional authority cannot be added there. cpp-httplib, which SCE vendors, is not an adapter of this binding: it takes a proxy only as `set_proxy(host, port)` written in code, reads no proxy variable and speaks HTTP/1.1 only.

### 22.7 Conformance Kit

One kit per language holds every adapter, SCE's in SCE's lanes and an embedding's in the embedding's own tests. It runs a client machine on the adapter under test against a server machine on SCE's server, each server and proxy on a loopback port of its own under a test authority the kit makes, which the adapter is told to believe as an operating system is told to believe an authority its administrator installs:

- an envelope reaches the server's machine once and the reply it sends reaches the client's;
- a server under an authority the adapter was not told to believe is refused as `Tls`;
- the exchange goes through an explicit proxy, by `CONNECT`;
- through a proxy that inspects TLS: an adapter that believes its authority reaches the server and the proxy reads the exchange in the clear, and one that does not is refused as `Tls`;
- a response lost after the server acted: the proxy drops the response to the exchange that carried an envelope; the client sends it again under its retry policy, the server's machine sees it once, and the reply it made reaches the client once, from the mailbox;
- an exchange the server holds past the request's bound is answered as `Timeout`, in about the bound;
- message signatures (§22.9): a client under `verify:` reaches a server under `sign:` through a proxy that inspects TLS and alters what the server answers, its `Sce-Mesh-First`, its body, or an earlier response replayed in its place; the client takes nothing of each, every request meanwhile acknowledges nothing, the machine is told once (§16.7 row 19), and the envelope the server kept arrives once the responses verify again;
- of an adapter that carries blobs too (§22.10; amended by ADR 0153): an upload is whole or absent, and a download streams and ends short on a changed chunk, each over HTTP/1.1 and over HTTP/2.

In Rust the kit is `sce_rust_mesh::https::conformance` behind the feature `https-conformance`: a `Harness` makes the adapter under test, told which authorities to believe and which proxy to use, and each item above is a function over it. The test target `https_conformance` runs it against `HyperTransport`. In C++ the kit is `SCE::Mesh::HttpsKit::Kit` (`tests/mesh/https_kit`): an `AdapterFactory` makes the adapter under test for each case, and the suites `mesh_https_curl_adapter_conformance` and `mesh_https_winhttp_adapter_conformance` run it against libcurl and WinHTTP. It holds them as well to two cases of an instance of an open machine (amended by ADR 0181): a fence's `412` reaches the client whole, every field and byte of it, and fences an instance over the adapter once; and the `If-Match` a request names and the `ETag` a response offers pass as written, so an instance over the adapter joins and then makes every exchange under the incarnation it was offered.

### 22.8 Implementations

| Core | Server | Client | Adapter |
|------|--------|--------|---------|
| Rust `sce-rust-mesh`, feature `https` | `https::server::HttpsServer`: hyper 1 on tokio, HTTP/1.1 and HTTP/2 on one listener, rustls (`server_tls`), the mailbox as the endpoint's transport (`MailboxTransport`), the subscriptions to a pool's values (`keep_subscriptions`) | `https::client::HttpsClient` over the port, the core's transport `HttpsClientTransport`, which takes the machine's subscribes (`Transport::subscribe`) | `HyperTransport` |
| C++ (generated `TransportRouter`) | — | the router's `https` arm over `SCE::Mesh::HttpsTransport`, given by the host at construction; its decisions a core of their own, `SCE::Mesh::Https::ClientCore` | libcurl, WinHTTP |
| Rust `sce-rust-mesh`, feature `browser`, in a page (`sce-rust-browser-node`) | — | `https::browser::BrowserClient` in the page's WebAssembly module, stepped by the page's script `backends/rust/browser-node/js/node.mjs` | the page's `fetch` |
| Kotlin `sce-kotlin-mesh`, Swift `SceMesh` | — | — | — |

**A browser is a node.** Amended by ADR 0117 (D1 to D3, D5, D6, D9). The client's decisions are one core with no thread, lock or clock (`client_core`), which takes what happened and answers what to do; the native client is the shell of threads around it, and a page is the other shell, of the platform's own parts, around the same core built for `wasm32-unknown-unknown`. The page's script carries each exchange with `fetch`, in mode `same-origin`, to the origin that served the page and to no other; signs with an Ed25519 key of the Web Cryptography API made not extractable and kept as a `CryptoKey` in IndexedDB, over the signature base the module makes, and a platform without Ed25519 is refused by name, with no key of the page's own memory in its place; waits with the page's timers; and keeps what the page accepted in IndexedDB, each write one transaction of durability `strict`, before the page is told it is accepted. A browser node's binding is `receipt: durable` under `authenticator: key`: the store releases an accepted envelope when the server's `200` carries it (`Carried`), and the node asks for a persistent bucket and publishes which it has. Of the pages of one origin, the one that holds the exclusive Web Lock of the node's name speaks; the others accept into the same store, which the speaking page takes from, and hear what it publishes over a `BroadcastChannel`; a page that ends releases the lock, and the next restores from the store. The kit (`backends/rust/browser-node/kit`) holds the browser shell to this server (`sce-rust-mesh`'s example `https_echo`) under Node and in headless Chrome and Firefox, in the lane `wasm32-scenarios`.

**A node hosts its page's machine.** Amended by ADR 0117 (D11). A page's machine runs in the node's module (`sce_rust_mesh::page`, feature `browser`) on an endpoint whose transport is the node: what the machine sends its server is an envelope the node accepts, what it subscribes to (ADR 0152, D6) is the node's subscription, and every tell of the node reaches it as its link's event, so a request is correlated by the machine's own router and a fence is row 20 to it, as on a native host. The page's script carries the machine's effects and decides none of them, and serves the page the machine's port, `node.port()`: `raise`, `subscribe` and `subscribeValue`, the `MachinePort` the generated surface binds to. A node whose settings name another server, or other values than the machine's binding subscribes to, is refused when the machine is made. The kit holds the chain, page, surface, port, node and server (the crate `sce-browser-node-kit`, `backends/rust/browser-node/kit/machine`), through an answer, a value, a `412` and a new incarnation.

**A node brings the proof of a person.** Amended by ADR 0117 (the amendment of 2026-12-27; the model `docs/formal/BrowserPerson.tla`). A node whose settings say `person: "required"` or `"accepted"`, as its machine's `members.person.proof` does, joins for a person when its page asks: `node.signIn()` answers the address of the identity provider, made of what the server gives under `/sce-mesh/login/<machine>` (section 22.1), the offer's challenge as the `nonce`, and a `state` and a PKCE verifier of the node's own. The trip is a row of the store beside the incarnation, so each page of the origin answers the same address, the person returns into any of them, and a page that ends on the trip leaves nothing to release. The module's `takeRedirect()` takes the answer out of the address of the page before any other script runs, and the node's store compares and spends its `state`. The core sends the code as the proof until the server says what became of it, after what the store holds of whoever stands, for 5 s at most, and the store takes the incarnation in the transaction that lets go of the one before. What a store kept of a person is shown, and their machine made, at the first `200` under their incarnation since the node started, and by no page before; when the server, the page's clock, the next confirmation or the person ends their time, the machine takes the fence, its last snapshot is told, the port gives `null`, and the page is told by whom. `node.signOut()` lets go in the store first, refused with their number while the server does not hold every envelope the store accepted unless the page says that they may go, and then gives the incarnation up by a `DELETE` (section 22.4) that outlives the page. The kit holds each of these to the server of the chain with an identity provider of its own.

**A C++ instance.** Amended by ADR 0181 (D1 to D9). The C++ client is split as the Rust one is: `SCE::Mesh::Https::ClientCore` takes what happened and answers what to do, in the Rust core's vocabulary, with no thread, lock or clock, and `Client` is the shell of threads around it. It is held to the Rust core by the Rust core's own trace: a Rust test writes the inputs and effects of every run of the core's scenarios to `tests/mesh_corpora/https_client_core_corpus.json`, and a C++ test replays every run, a run the C++ core does not serve (a frame that names a member, a durable receipt's `Carried` and `Held`) listed by name with its reason; the rules of the freshness step are held to `https/fresh_step.rs` the same way (`tests/mesh_corpora/https_fresh_step_corpus.json`). An instance of an open machine generated for C++ posts bare under version 1, `<base>/sce-mesh/1/<machine>/<instance>`, which the server takes as it takes a Rust instance's path under 2; it joins, makes every exchange under the incarnation it was offered with its low-water mark, signs the value of the freshness step under `key`, and on a fence tells its router what the server had not acknowledged, which the router raises as §16.7 row 20 and lets go of before any restart could send it again. Two behaviours of the C++ client have no counterpart in the Rust core and are off in every run of the corpus, each with an end: row 10 for a name the server refused, and a bearer token read for each exchange. The binding's retry policy is the C++ router's, as it is the Rust router's: the client hands back what no exchange took with the attempts it was offered with, and the router counts on from them (ADR 0181, D12). The C++ adapters are held to two more cases of the C++ kit (`tests/mesh/https_kit`): a fence's `412` reaches the client whole, and `ETag` and `If-Match` pass both ways. A Rust and a C++ instance run one scenario against one Rust server per authenticator (`tests/mesh/open_instances`), and what the server saw and each was told are compared.

The peer table of §19 names the binding with `PeerLink::HttpsDial` (the URL, the authenticator, the hold) on the side that posts and `PeerLink::HttpsAccept` (the address, the authenticator and the bounds) on the side that keeps the mailbox. The server tells its host what the binding observes through one call that returns once the macrosteps it caused have run, which is what lets an exchange answer with the replies its own request made. Each call carries the events of one client (amended by ADR 0109, decision D15): `ServerHost::deliver` is called concurrently for different clients, and one call at a time for each client, in the order the binding observed that client's events, so what the host is told of a client arrives in the order it was decided while the exchanges of different clients reach the host at once; a keyed pool runs their sessions beside each other and commits their checkpoints together (§10.11), and a host of one endpoint takes a lock of its own; everything else a host feeds its endpoint is the `LinkEvent`s every binding gives (§18.4, §20.4), and every decision stays in the core. The client gives two more, because its server keeps a mailbox: `Interrupted`, for an exchange that failed at the transport, which ends readiness and leaves every request waiting (§22.4), and `Restarted`, for a response of a new incarnation, on which the core sends each request still waiting on the server again (§22.4); its `Lost` is its stop. The C++ client keeps the same rule: its `notReady` reaches only the buffer and row 1, and its `restarted`, told on the same edge, has the router send again each request still waiting on the binding (`SCE::Mesh::Https::WaitingRequests`, each request kept as it left). The generated router holds no envelope for a checkpoint, so it has no request that has not left yet.

A duplicate of a request is answered with the reply the first copy produced, from the §10.5 window's reply cache (docs/adr/0107, D4). A server whose host checkpoints its endpoint (§10.11) answers an exchange that carried envelopes only once a durable checkpoint holds them, so a `200` never acknowledges an envelope a crash of the server would lose. The host's `ServerHost::deliver` answers when a `200` may acknowledge them (`Durability`), one of three:

- `Now`: the endpoint does not checkpoint, which is answered as before, or a durable checkpoint already holds every envelope. A keyed pool (§14.4) answers this, since each session's checkpoint is written in the run that took the envelopes in, when `Pool::acknowledge` gives the acknowledgement: every envelope's receipt is settled, and what the pool refused for good is answered.
- `After(n)`: `n` is the endpoint's `sealed_through()` read under the exclusion it admits and seals under, just before the first envelope was admitted; every envelope admitted after it is held by a checkpoint above that number, and the host tells the server each checkpoint it reports durable (`HttpsServer::durable`). This is the answer of a host of one endpoint whose checkpoints become durable after the call returns. The exchange waits for one above the number, at most `max_hold_ms`.
- `NotDurable`: the checkpoint that would hold them was not made durable (the store failed the write, or the fence refused it) or the session that took them in was dropped first, or none took one in for what passes by itself (§14.4), as a pool's receipt that is pending or lost says. A host that panics while it is handed them is answered as this too: nothing then says what it took in.

An exchange answered `NotDurable`, or `After(n)` past `max_hold_ms`, is answered `503` with `Retry-After`, as load shed (§22.4), and the client carries the envelopes again, which the §10.5 window drops as duplicates while the session that took them in still holds them; the copy's own checkpoint then holds the first, and its exchange is answered `200`. Since the exchange is carried again whole, its client is told of no request in it that no session took in (docs/adr/0248, D5). For a client that goes on without some of what it carried (§22.3) the server asks `ServerHost::deliver_in_part` instead, whose answer names the envelopes the `Durability` is not of: a keyed pool's `Pool::acknowledge_in_part`, and by default none, so that a host that does not say it takes an exchange whole or not at all. A poll, which carries nothing, waits for no checkpoint.

### 22.9 Message Signatures

Added by ADR 0109, decision D9. Amended by ADR 0117, decision D4 (the freshness step). TLS authenticates a connection, and a client on a network that inspects TLS believes the inspecting proxy's authority (§22.6), so TLS alone does not tell what the server sent from what the proxy wrote, and a credential in `Authorization` is read by the proxy. HTTP Message Signatures (RFC 9421) with Ed25519 sign the exchange itself, end to end across any intermediary: a response by a key of the server's host, a request by a key of the client's.

**The profile.** Every signature is RFC 9421's: the signature base of section 2.5 over the components it covers and its `@signature-params`, kept under the label `sce` in `Signature-Input` and `Signature`, the algorithm `ed25519` (section 3.3.6) named as `alg="ed25519"`, and `tag="sce-mesh-1"` (section 2.3), which keeps a signature another application of the same key made from being taken for one of this binding. A body is bound by its digest, `Content-Digest` (RFC 9530) with the member `sha-256`. What a signature covers is fixed by this section and by what the message carries, never read from the message: a verifier builds the list it expects, and refuses a signature that covers another, names other parameters, or covers a field the message lacks. `@target-uri` is the exchange URL normalized: the scheme and the host in lower case, the scheme's own port left out, an empty path written `/`. A server reads it from the request's `:authority` or `Host` and the scheme it was reached under, so a reverse proxy in front of a server passes on the `Host` the client sent.

**Responses.** An accepting side that names `sign: <key_id>`, a `sign` key of the server's host (docs/SCE_HOST_FEATURES.md section 13), signs every answer of a status that changes what the client holds, a `200`, a refusal `401` and a fence's `412` (`SIGNED_STATUSES`), to a request carrying a nonce, `keyid` the key's id. The signature covers, in this order, `@status`, `content-digest`, then `sce-mesh-epoch`, `sce-mesh-first`, `sce-mesh-fresh`, `etag` and `sce-mesh-untaken`, each when the response carries it, and of the request it answers (`;req`) `@method`, `@target-uri`, `content-digest` when that request carries one, `sce-mesh-ack`, `sce-mesh-nonce` and `if-match` when that request carries one (amended by ADR 0181, decision D7: `sce-mesh-epoch` is covered when carried, as the table of the Rust host core says, and a `200` always carries it, §22.2; amended by ADR 0152, decision D3: the request's `content-digest`, which every request signed under `key` carries, binds the response to the body it answers, and so to the cursors of the subscriptions that body names, so a response is taken as the answer to no other body). `Sce-Mesh-Nonce` is a request header of 16 random bytes in base64url without padding that a client which verifies or signs draws for each exchange, so a response answers one request: an earlier response replayed to a later request does not verify. The numbering headers are covered because a forged `Sce-Mesh-First` would make the client acknowledge envelopes it never took in, which the server would then delete.

**What a client under `verify:` takes.** A dialing side that names `verify: <trust_set>`, a trust set of the client's host by its name, rotated by `kid` as trust sets are (docs/SCE_HOST_FEATURES.md section 10), takes a `200` only when a key of the set, chosen by the signature's `keyid` alone, signed it as above for the request it came back on. A `200` that does not verify (no signature of the profile, a `keyid` of no key of the set, a signature that does not verify, a `Content-Digest` that is not the body's) is taken nothing of: no envelope of it reaches the core and nothing is acknowledged, so the mailbox keeps what it held for a response that verifies; what its request carried is handed back as not sent, which a copy sent again under the binding's retry policy makes good, the server's §10.5 window dropping one it took; readiness stands as it was; and the machine is told §16.7 row 19 (`responseUnauthenticated`) once per edge, from the first such response after one that verified. The client tries again on its backoff. The check is in the binding's semantics (§22.6), so every adapter, SCE's or an embedding's, gets it. A client that names `verify:` is never run without its trust set: a host that holds no set of that name, or that gives the C++ client no cryptography, is refused when the client starts.

**Requests: the `key` authenticator.** The client's host generates an Ed25519 key pair once (docs/SCE_HOST_FEATURES.md section 13) and keeps it. Every request is signed by it over, in this order, `@method`, `@target-uri`, `content-digest`, `sce-mesh-ack`, `sce-mesh-epoch` and `sce-mesh-fresh` when the request carries them, `sce-mesh-hold-ms` and `sce-mesh-nonce`, then `if-match`, `sce-mesh-mark` and `sce-mesh-joining` when the request carries them (an instance's, §22.5), and `sce-mesh-partial` when it does (§22.3), with `created` (seconds since the Unix epoch) and `keyid` the key's COSE key thumbprint (RFC 9679) in base64url without padding. The request offers the public key in `Sce-Mesh-Key`: the `COSE_Key` of the members its key type requires (`{1: 1, -1: 6, -2: x}`, the thumbprint's input) in base64url without padding. No `Authorization` is sent. The server verifies the signature under the key the name is pinned to, holds the body to its signed digest, and refuses a `created` further than `max_skew_ms` from its clock, either way. A name pinned to no key is pinned, at the first exchange answered `200`, to the key the request offered when that key made its signature (§22.5); a server may instead take only a key its host registered for the name in the credential store. A request signed by another key, or whose body is not the one signed, is answered `401` with `WWW-Authenticate: SCE-Signature`; one that signs no fresh value where the binding names `fresh_ms` is refused as the freshness step below says. Nothing an inspecting proxy reads lets it act as the client: a replayed request carries envelopes the §10.5 window drops and an acknowledgement that drops nothing new.

**The freshness step.** Added by ADR 0117, decision D4. A request signed while someone could sign with the client's key is of use to them for as long as they keep it, unless what it signs is of a time. The binding of an open machine (ADR 0113) under `authenticator: key` names `fresh_ms`, the step, which has no default and is required there, and is refused on any other binding. Every answer of its server to a request it admitted carries `Sce-Mesh-Fresh`, the present value: `<step>.<tag>`, the step the server's clock is in (milliseconds since the Unix epoch divided by `fresh_ms`) in decimal and the tag the HMAC-SHA-256 of the name the request posts under and the step, under a key the server draws when it starts and gives to nobody, in base64url without padding. The server holds no state for it. A request signs the last value its client was given, and is taken only when that value is the server's for its name, of the present step or the one before; a request that signs an older value, or none, is refused before anything of it is taken in (no pin is written, no name taken, no body read), `401` with `WWW-Authenticate: SCE-Signature error="use_fresh"` (the form of RFC 9449 section 9 for a nonce a server provides) and the present value in `Sce-Mesh-Fresh`. Its signature verified, so it counts against no rate of failed authentications. Since a refusal changes what the client signs, under `sign:` it is signed as a `200` is, over `@status`, `content-digest` (of its empty body), `sce-mesh-fresh`, and the same components of the request; a `200` that carries a value covers it too. A client takes a value from a `200` it takes and from a refusal that verifies (under `verify:`), and keeps the latest step: one that arrives late gives back no older value. After a refusal what the request carried goes again first, at once when the client now holds a value other than the one refused, after the lane's backoff when it does not. A server that starts again draws another key, and each client is refused once. What this gives is told in that form and no larger: one who could sign with the client's key, and kept what they signed, is served in the step after they lost the key and no later; while they hold it they act as the client. `docs/formal/Freshness.tla` is the protocol, and the rules over its numbers (`https/fresh_step.rs`) are proved by Verus (ADR 0115 D13).

**What it does not give.** Confidentiality from a proxy the client's operator trusts: it reads the exchange. A document that must keep a value from it seals the value to a key the proxy lacks (`sce-host-cose-encrypt0`). A record signed by name and kept or forwarded beyond the exchange (`sce:payload`, ADR 0107 Open question 1) is a later step, after ADR 0101's steps 4a and 4b; until it lands a document signs bytes it holds.

**Keys and checks.** `sign` and `verify` are each a key's id or a trust set's name of 1 to 64 bytes, and `max_skew_ms` and `fresh_ms` each a positive integer that fits 32 bits, named only beside `authenticator: key`, the one authenticator that reads them; each is refused as `mesh/topology-invalid-binding-field` naming the key, and so is any of them on the other side. The bindings on one address sign with one key: a server is not built for an address whose bindings name two. The profile is a wire surface of its own, `pre-release` (SCE_WIRE_CONTRACTS.md); RFC 9421's Appendix B.2.6 and the cases of `tests/mesh/https_signature_cross_language.json`, each computed apart from both implementations (a closed request, a join, a request under an incarnation with its mark, one that signs a fresh value, an offer's `200` with its `ETag`, a fence's `412`, a refusal `401` that gives a value, a `200` to a request that carried no digest, a request that may be taken in part and the `200` that names what was not), hold the Rust host core and the C++ client to the same bytes, and a Rust test fails when a row of the table is covered by no case.

**Implementations.** The Rust host core signs and verifies in `sce_rust_mesh::https::signature`, on `sce_rust_crypto`'s Ed25519, the one the host features sign their COSE objects with; its server takes `ServerSettings::signer` and `Authenticator::Key`, its client `ClientSettings::verify` and `Credential::Key`. The C++ client signs and verifies in `SCE::Mesh::Https::Signatures` (`mesh/transports/HttpsSignature.h`), whose `kTable` and `kSignedStatuses` are the rows and statuses of the Rust host core's `TABLE` and `SIGNED_STATUSES` in their order (amended by ADR 0181, decision D7), on the host's cryptography (`host/CoseCrypto.h`; libsodium in `host/SodiumCoseCrypto.h`), which the host hands the router in `ClientHost::crypto`, its key and trust sets through `Credentials::requestKeySeed` and `Credentials::trustSet`.

### 22.10 Blobs

Added by ADR 0153, decisions D5 to D8. A reference to a blob crosses in an envelope (§22.3); its bytes do not. They go beside the client's exchanges, by routes of their own under the name it posts under, `<name>` a machine or the pair of an instance (§22.1), on a binding whose accepting side names `blobs`:

| Request | Answer |
|---|---|
| `POST <base>/sce-mesh/<version>/<name>/blobs`, the bytes of the blob as the body | `200`, and the reference granted to the client as `application/cbor`: the array of its handle, its size and its SHA-256 in deterministic CBOR |
| `GET …/blobs/<handle>`, with at most one range of `Range` | `200` with the bytes, or `206` with the part and its `Content-Range`; `Repr-Digest` and a strong `ETag` of the whole blob on either |
| `DELETE …/blobs/<handle>` | `200`: the client's grant is over, or was. What the machine holds it holds on |

- **Who.** A request is let in as an exchange is, by the same authenticator, limiters and freshness step, and where the client is an instance it names its incarnation in `If-Match`; it joins nothing, renews no lease and pins no name, so a name no exchange has proved yet is answered `401`. An upload is judged by the incarnation again before its bytes become a blob. A blob is asked for by the handle the client was given and by no other: a handle it does not hold, another client's among them, is answered `404` whether or not the store has the blob. Where the instance acts for a person, the grant of an upload says for whom.
- **An upload is whole or absent.** It declares its `Content-Length` (`411` without one) and its `Content-Digest` (`400`), and is refused by its head, before a byte of it is read: `413` past the largest reference the machine takes, `429` past `new_blobs`, `507` where the client holds as many blobs or bytes as it may (`507` is WebDAV's, RFC 4918 section 11.5, taken as RFC 4331 takes it, for a quota), `503` where `blob_streams` are carried. A blob the client holds already needs no room. Bytes that are not those declared, or a connection that ends before the last, leave no blob; an upload that was broken off counts against the client until `blob_timeout_ms` after its last chunk. Made again, it is answered with the same handle and begins the grant's time anew.
- **A download ends short where a byte cannot be vouched for.** Each chunk is checked before it is handed on. Where the first does not pass the answer is `500`; past that, and where `blob_timeout_ms` runs out, the answer ends before the length it said: over HTTP/1.1 the connection is closed, over HTTP/2 the stream is reset. What a client was handed is the blob only once all of it is there and its digest is the reference's. It asks for the rest by `Range` and goes on.
- **Signatures.** Under `authenticator: key` a request signs, in this order, `@method`, `@target-uri`, `content-digest`, `content-length` (an upload's two), `range`, `sce-mesh-fresh`, `sce-mesh-nonce` and `if-match`, each but the method, the target and the nonce where it carries it. Under `sign:` every answer to a request that was let in, and a refusal for freshness, is signed whatever its status, over `@status`, `content-digest`, `repr-digest`, `content-range`, `etag` and `sce-mesh-fresh` where carried, and of the request `@method`, `@target-uri`, `content-digest`, `range`, `sce-mesh-nonce` and `if-match`. The digest of a blob is known before its first byte, so a signed head covers every byte that follows it. Both are §22.9's profile with `tag="sce-mesh-blob-1"`, so neither kind of message is ever taken for the other. `Retry-After` is not signed: it says when to ask again and nothing of a blob.
- **Apart from the exchanges.** A transfer holds up neither of a client's two exchanges, and what it is answered says nothing of the client's readiness or its membership: a `412` refuses the transfer, and the fence is told by the next exchange. Answers carry `Cache-Control: no-store`. A server counts them in a family of their own (`sce_server_blob_transfers_total`).

**Implementations.** The server is given the store and the key of the handles (`HttpsServer::keep_blobs`), and a generated program gives both. A native client asks `HttpsClient::blobs` for a `BlobClient`, over the port `BlobTransport`, which carries one transfer a piece at a time; it is a port beside `HttpsTransport` and no part of it, so an adapter that carries exchanges alone stays one. `HyperTransport` implements both, a transfer on a connection of its own. A page calls `node.upload(file)`, `node.download(reference)` and `node.release(handle)` of its node, in any page of the origin, whether or not it speaks: it makes the transfer itself, under the incarnation the store holds and with the key the store keeps, and sends the `File` as it is, whose length the browser writes. Both shells run one core (`https::transfer`). The kit of §22.7 holds the native pair to an upload that is whole or absent and to a download that ends short on a changed chunk, over HTTP/1.1 and HTTP/2, and the browser kit holds the page's. No other language's client has the routes: its build refuses a document that holds a reference.


## 23. HTTP API Binding

Added by docs/adr/0238 (order step 8, items 2, 3, 13 and 17). The binding by which a system that is not SCE's asks a machine by a protocol of HTTP, a published standard's or the machine's own. The peer is a client: it is no machine of the deployment, has no document and proves no name, and what it sends and is sent is no envelope. A binding names it as `transport: http_api`, and its target is any `#<name>` that is no machine's, which is what the document answers. The machine is a keyed pool (§14.4), and a machine that is one session declares `sessions: { key_from: none }`. Only the Rust host core carries it.

It complements §22 and shares none of its wire: a machine of SCE's reaches another by §22, whose exchange, mailbox and acknowledgement this binding has none of.

### 23.1 What the Machine Takes and Says

One request is one event, `service.request.http`, whose data is the record of `sce:std/http/http_request.scxml`; one answer is one send of the event `service.response.http` to the binding's target, whose data is the record of `sce:std/http/http_answer.scxml`. A request is answered by a run whose `_event.invokeid` is that request's, as every reply is matched to its request (§10.7): the run that takes it in, or a later one whose send names the id it kept (`sce:answers`). The document imports both records, and the build and the server read no other shape.

What the request says is read before the machine sees it, so a document compares values and no spellings:

- `path` is the segments below the binding's `path`, each percent-decoded; a segment that is empty is one, so `/Users/` is `Users` and an empty text.
- `query` is the parameters in the order the target writes them, name and value each percent-decoded, `+` a space; one without `=` has the empty value.
- `if_match` and `if_none_match` are the entity tags of the two headers as they stand, quotation marks and `W/` with them, or the one text `*`; a header that is absent is the empty list.
- `media_type` is the body's, in lower case and without its parameters.
- `body` is the values of its JSON text in document order, each at its place (`sce:std/json/json_node.scxml`), and `body_read` says how the reading ended. A body that is no JSON, nests too deep or holds more than the record has room for is told as such, and the document answers it.

The request's id is a UUID of version 4 (RFC 9562): 122 bits of the operating system's random source, so it was never given before and tells nothing of when it was drawn.

The answer is written the same way back: its `body` is a list of values, and the server writes the text. An answer no HTTP message can say is not sent (§23.4).

### 23.2 Keys

| Key | Meaning | Default |
|---|---|---|
| `listen` | `<host>:<port>` the server accepts on; one address leads to one machine, by one protocol | required |
| `path` | where the machine's API begins: `/`, or segments of letters, digits, `-`, `.`, `_` and `~` | required |
| `authenticator` | `bearer`: a token the server's configuration holds, sent as `Authorization: Bearer <token>` | required |
| `max_body_bytes` | the largest request body taken in | 1048576 |
| `answer_ms` | how long the server waits for the machine's answer | 10000 |
| `rate` | the edge's limiters, as in §22, of which a client without a name has two: `address` and `failed_auth`, with `max_tracked`; `none` turns them off | as in §22 |
| `trusted_proxies` | the proxies whose `Forwarded` header names the client's address, as in §22 | none |

How much of a request the machine is told is the record's, in the build that generated the machine: the named bounds `http_segments`, `http_segment`, `http_parameters`, `http_parameter_name`, `http_parameter`, `http_tags`, `http_tag`, `http_body_nodes`, `json_name` and `json_text` are moved as every named bound is (`sce-codegen --limits`), and the server reads them from the peer table, so neither side is told of the other.

With the library's bounds a request is larger than the stack of a thread, so the deployment names the platform of the machine, `platform: { class: ap, os: linux }` or another system of that class (§14): the machine then keeps what a request holds on the heap, as much of it as came. A machine of no platform keeps it in itself, and the build refuses that one by its size (`codegen/inline-value-over-stack-budget`).

### 23.3 What a Build Refuses

A key that holds no value above is `mesh/topology-invalid-binding-field`, and one this binding does not have `mesh/deploy-unknown-binding-field`. The rest is `mesh/deploy-invalid-http-api-binding`, on the binding or its key:

- the machine is no keyed pool, or the target names a machine of the deployment;
- `receipt:`, `retry:` or `auth:`, none of which it reads; `deadline_ms:` is refused as on every binding that holds no request (`mesh/deploy-deadline-on-one-way-binding`);
- another binding of the device, on this transport or `https`, accepts at the same address;
- the document has no transition for `service.request.http`, imports another record for either event or none, sends the target another event, or answers it nothing. An answer that leaves a field of the record out is refused as any `<send>` is, as `validation/event-payload-field-missing`: a header the answer has none of is given as `null`, the value a variable of the field's type holds for it.

A `<invoke type="sce:mesh-rpc">` that may reach the client is `mesh/topology-request-over-one-way-binding`: the client asks and takes no request.

### 23.4 What the Server Answers by Itself

What no document can judge the server refuses without telling the machine. It asks in this order, and the first that refuses is the answer, so a client without a token learns whether a path is served and nothing else:

| The request | Is answered |
|---|---|
| reaches a server that is stopping | `503` |
| passes the rate of its address | `429` |
| is for a path that is not under the binding's | `404` |
| would be one more in flight than the server takes at once | `503` |
| comes from an address whose failed authentications passed their rate; no token is looked at | `429` |
| holds none of the tokens | `401` with `WWW-Authenticate: Bearer` |
| has a method longer than the record holds | `501` |
| has more in its target than the record holds: segments, parameters, or the length of one | `414` |
| has a target that is no text: a `%` without two digits after it, bytes that are no UTF-8, U+0000 | `400` |
| has a conditional header that is no list of entity tags and not `*` alone, more than one `Content-Type`, or one that is no text | `400` |
| has more in one of those headers than the record holds | `431` |
| has a body longer than `max_body_bytes` | `413` |
| has a body that did not arrive in its time | `408` |

Of the target and the headers, the first at fault in the order method, path, query, `If-Match`, `If-None-Match`, `Content-Type` is the answer. A precondition nobody can read is refused and never left out, since a request without it is another request.

After these the machine is told, and the answer is the machine's, whatever its status. The server gives one of its own in four cases more:

- `503` where no answer can come any more: the write that would hold the run was refused, or the session was dropped before it was made. The client is told at once.
- `503` where the machine said nothing within `answer_ms`.
- `500` where the machine's answer is one no HTTP message can say: a status outside `200` to `599`, an entity tag that is none, a value no header holds, a list of values that is no JSON text, a body without a media type or under a status that has none (`204`, `205`, `304`). The machine is told as of every send that failed (`error.communication`).
- `500` where no session of the machine can take the request, now or when it comes again: what the store holds of the session cannot be read, or the request lacks the key the deployment tells the sessions apart by. The machine is told nothing, and the host reads why.

A client that got `503` after its request was told does not know whether it was carried out, and learns it by asking again. The client is never answered before what the machine did is kept: a machine that checkpoints hands its answer to the server only once the write that holds the run is durable (§10.11).

Every answer of the server's own has an empty body, and a `429` and a `503` say in `Retry-After` how long to wait. A `HEAD` is a request like any other, and is answered with the length of the body the machine gave and without it. The host is told of each `5xx` of the machine's and of each `500` of the server's, without a text of the client's.
