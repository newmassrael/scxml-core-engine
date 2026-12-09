// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! W3C SCXML URIs, reserved names, and well-known string literals.
//!
//! Ports C++ `sce/include/common/SCXMLConstants.h`. Values are compile-time
//! constants so the generated code can reference them without allocations.

// ── W3C SCXML I/O Processor URIs (`_event.origintype` for outbound sends) ──

/// SCXML Event I/O Processor (§scxml-C-1). Default `origintype` for
/// events sent through the internal engine or between AOT parent/child SMs.
pub const SCXML_EVENT_PROCESSOR_TYPE: &str = "http://www.w3.org/TR/scxml/#SCXMLEventProcessor";

/// BasicHTTP Event I/O Processor (§scxml-C-2). Used for `<send type="...">`
/// targeting an HTTP URL via `HttpSendRequest` (the `http` module, which is the
/// `http-send` feature).
pub const BASIC_HTTP_EVENT_PROCESSOR_TYPE: &str =
    "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor";

/// Internal target keyword — events sent to `#_internal` are placed on the
/// internal queue with high priority (§scxml-C-1).
pub const INTERNAL_TARGET: &str = "#_internal";

/// Parent target keyword — child state machines use `#_parent` to send events
/// back to their invoking parent (§scxml-6.2).
pub const PARENT_TARGET: &str = "#_parent";

/// Session ID target prefix — `#_scxml_{sessionid}` routes events to a
/// specific session's external queue (§scxml-6.2).
pub const SCXML_SESSION_TARGET_PREFIX: &str = "#_scxml_";

/// What every SCXML Event I/O Processor location begins with, before the
/// percent-encoded session id (`io_processors::scxml_location`): the other
/// spelling of a session's address (§scxml-C-1). Alone, it names no session.
pub const SCXML_LOCATION_PREFIX: &str = "sce://scxml/";

/// Invoke target prefix — `#_{invokeid}` routes events from parent to a specific
/// invoked child state machine (§scxml-6.4).
pub const INVOKE_TARGET_PREFIX: &str = "#_";
