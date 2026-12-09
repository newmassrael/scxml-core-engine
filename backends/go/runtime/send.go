// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

package sce

import (
	"fmt"
	"math"
	"strings"
	"time"
)

// §scxml-6.2: Send action helpers (target validation, routing classification,
// delay parsing).
//
// Ports Rust send helpers from backends/rust/runtime/src/helpers/send.rs.

// IsInvalidTarget checks if target is invalid (starts with '!') (§scxml-6.2).
//
// Ports Rust send::is_invalid_target.
func IsInvalidTarget(target string) bool {
	return target != "" && strings.HasPrefix(target, "!")
}

// IsInternalTarget checks if target uses the internal event queue (§scxml-C-1).
// Target #_internal routes events to the internal queue (high priority).
//
// Ports Rust send::is_internal_target.
func IsInternalTarget(target string) bool {
	return target == InternalTarget
}

// IsChildInvokeTarget checks if target is a child invoke session (§scxml-6.4).
// Targets matching #_{invokeid} (but not #_parent, #_internal, or #_scxml_*)
// are child invoke targets.
//
// Ports Rust send::is_child_invoke_target.
func IsChildInvokeTarget(target string) bool {
	if !strings.HasPrefix(target, InvokeTargetPrefix) {
		return false
	}
	// Exclude special reserved targets
	if target == ParentTarget || target == InternalTarget {
		return false
	}
	// Exclude SCXML session targets
	if strings.HasPrefix(target, SCXMLSessionTargetPrefix) {
		return false
	}
	return true
}

// ExtractInvokeID extracts invoke ID from a child target (§scxml-6.4).
// Given "#_{invokeid}", returns "{invokeid}".
//
// Ports Rust send::extract_invoke_id.
func ExtractInvokeID(target string) string {
	if strings.HasPrefix(target, InvokeTargetPrefix) {
		return target[len(InvokeTargetPrefix):]
	}
	return target
}

// IsHTTPTarget checks if target is an HTTP URL (§scxml-C-2).
//
// Ports Rust send::is_http_target.
func IsHTTPTarget(target string) bool {
	return strings.HasPrefix(target, "http://") || strings.HasPrefix(target, "https://")
}

// ValidateTarget validates a send target (§scxml-6.2).
// Returns nil if valid, or an error if invalid (error.execution should be raised).
//
// Ports Rust send::validate_target.
func ValidateTarget(target string) error {
	if IsInvalidTarget(target) {
		return fmt.Errorf("invalid target value: %s", target)
	}
	return nil
}

// IsUnreachableTarget checks if target is unreachable (§scxml-C-1).
// Empty or "undefined" targets indicate unreachable sessions, requiring
// error.communication.
//
// Ports Rust send::is_unreachable_target.
func IsUnreachableTarget(target string) bool {
	return target == "" || target == "undefined"
}

// MeshPeer returns the peer a <send target> names and true, when it names
// one: `#` followed by at least one character, where `#_` stays reserved for
// the targets §scxml-6.2.4 defines (`#_internal`, `#_parent`, ...).
//
// Ports Rust send::mesh_peer. Every copy of the predicate reads
// tests/mesh/mesh_target_cases.json, so a target one of them routes over Mesh
// is one they all do.
func MeshPeer(target string) (string, bool) {
	peer, ok := strings.CutPrefix(target, "#")
	if !ok || peer == "" || strings.HasPrefix(peer, "_") {
		return "", false
	}
	return peer, true
}

// IsMeshTarget reports whether a <send target> names a Mesh peer (see MeshPeer).
func IsMeshTarget(target string) bool {
	_, ok := MeshPeer(target)
	return ok
}

// SendTargetKind names where a <send> to the SCXML Event I/O Processor goes
// (§scxml-6.2.4, §scxml-C-1).
type SendTargetKind int

const (
	// TargetSelfExternal is the sending session's own external queue.
	TargetSelfExternal SendTargetKind = iota
	// TargetInternal is `#_internal`: the sending session's internal queue.
	TargetInternal
	// TargetParent is `#_parent`: the session that invoked this one.
	TargetParent
	// TargetSession is a session named by `#_scxml_<id>` or its published location.
	TargetSession
	// TargetInvocation is `#_<invokeid>`: an invocation of the sending session.
	TargetInvocation
	// TargetMesh is `#<name>`: a machine an SCE Mesh deployment binds.
	TargetMesh
	// TargetUnreachable is a value naming no session: error.communication (§scxml-C-1).
	TargetUnreachable
	// TargetUnsupported is a value this processor cannot address — `bogus`,
	// `!invalid`, or a URI of any scheme but its own locations, an http(s) URL
	// included, which only a BasicHTTP send reaches: error.execution
	// (§scxml-6.2.4).
	TargetUnsupported
)

// SendTarget is a classified target value: its kind, and the session id
// (TargetSession) or invoke id (TargetInvocation) it names.
type SendTarget struct {
	Kind SendTargetKind
	ID   string
}

// ClassifyTarget reads a target value (§scxml-6.2.4, §scxml-C-1).
//
// The table C++ `SendHelper::classifyTarget` holds, and every channel's: a
// `target` written in the document and a `targetexpr` evaluated at run time
// are the same value and go to the same place, sent at once or after a delay.
// A URI of another scheme — C++'s `Uri` and `Http`, which its Interpreter's
// target factory may serve — is TargetUnsupported here, as it is for every
// generated machine.
func ClassifyTarget(target, ownSessionID string) SendTarget {
	if IsUnreachableTarget(target) {
		return SendTarget{Kind: TargetUnreachable}
	}
	if IsInvalidTarget(target) {
		return SendTarget{Kind: TargetUnsupported}
	}
	if IsInternalTarget(target) {
		return SendTarget{Kind: TargetInternal}
	}
	if target == ParentTarget {
		return SendTarget{Kind: TargetParent}
	}
	if session, ok := ClassifySessionTarget(target, ownSessionID); ok {
		return session
	}
	if IsChildInvokeTarget(target) {
		return SendTarget{Kind: TargetInvocation, ID: ExtractInvokeID(target)}
	}
	if IsMeshTarget(target) {
		return SendTarget{Kind: TargetMesh}
	}
	return SendTarget{Kind: TargetUnsupported}
}

// ClassifySessionTarget reads a target that names a session by its id, for
// ClassifyTarget, and reports false for a value that is neither spelling of one.
//
// A session has two spellings of its address: `#_scxml_<id>`, the id as
// written, and the location it publishes, `sce://scxml/<id>`, the id
// percent-encoded (ScxmlProcessorLocation), whose escapes are read as the
// octets RFC 3986 makes them; those octets are an id only when they are UTF-8.
// The sender's own id, and the empty id of `#_scxml_`, is TargetSelfExternal;
// a location whose id is empty or is not UTF-8 names no session and is
// TargetUnreachable; any other id is TargetSession, which the engine reaches
// only when it is the sender's parent or a running child. The one reading of
// a session address on this runtime: ClassifyTarget takes it for every target
// value, written or computed. tests/send_target/session_target_cases.json holds
// the cases every lane's reader is held to.
func ClassifySessionTarget(target, ownSessionID string) (SendTarget, bool) {
	if sessionID, ok := strings.CutPrefix(target, SCXMLSessionTargetPrefix); ok {
		if sessionID == "" || sessionID == ownSessionID {
			return SendTarget{Kind: TargetSelfExternal}, true
		}
		return SendTarget{Kind: TargetSession, ID: sessionID}, true
	}
	if !strings.HasPrefix(target, scxmlLocationPrefix) {
		return SendTarget{}, false
	}
	switch located := SessionIDFromScxmlLocation(target); located {
	case "":
		return SendTarget{Kind: TargetUnreachable}, true
	case ownSessionID:
		return SendTarget{Kind: TargetSelfExternal}, true
	default:
		return SendTarget{Kind: TargetSession, ID: located}, true
	}
}

// RequiresTargetAttribute checks if send type requires a target attribute
// (§scxml-C-2). BasicHTTP Event I/O Processor requires a target URL.
//
// Ports Rust send::requires_target_attribute.
func RequiresTargetAttribute(sendType string) bool {
	return sendType == BasicHTTPEventProcessorType
}

// IsSupportedSendType checks if send type is supported (§scxml-6.2).
// Supported types: SCXML Event Processor (default), BasicHTTP Event Processor.
//
// Ports Rust send::is_supported_send_type.
func IsSupportedSendType(sendType string) bool {
	return sendType == "" ||
		sendType == SCXMLEventProcessorType ||
		sendType == BasicHTTPEventProcessorType
}

// ValidateBasicHTTPSend validates BasicHTTP send parameters (§scxml-C-2).
// Returns nil if valid, or an error if target is required but missing.
//
// Ports Rust send::validate_basic_http_send.
func ValidateBasicHTTPSend(sendType, target, targetExpr string) error {
	if RequiresTargetAttribute(sendType) && target == "" && targetExpr == "" {
		return fmt.Errorf("BasicHTTPEventProcessor requires target attribute")
	}
	return nil
}

// MaxDelayUs is the largest delay any engine can hold, in microseconds: the
// positive range of a signed 64-bit count, because Kotlin's Long is signed and
// every engine answers the same text the same way.
const MaxDelayUs uint64 = math.MaxInt64

// ParseDelayToUs reads a <send> delay as the CSS2 time §scxml-6.2 names, in
// microseconds.
//
// The grammar is ARCHITECTURE.md's "Durations (Single Source of Truth)":
// surrounding ASCII whitespace aside, a non-negative number (digits with an
// optional fraction of at least one digit, or a leading "." and digits; no
// sign, no exponent) followed directly by "ms" or "s", either case. The
// microseconds are computed in exact decimal, never through a float: a delay is
// held at the precision its text states, and a digit past the microsecond that
// is not zero rounds it up to the next one, since a delayed event is delivered
// no earlier than its delay. tests/durations/css2_time.json holds the cases
// every engine is measured against.
//
// Returns (0, false) when the text is not a time — a bare number included —
// so the caller raises the argument error rather than choosing a wait.
func ParseDelayToUs(s string) (uint64, bool) {
	s = strings.Trim(s, " \t\n\r\f\v")
	var number string
	var scale uint64
	switch {
	case len(s) >= 2 && strings.EqualFold(s[len(s)-2:], "ms"):
		number, scale = s[:len(s)-2], 1000
	case len(s) >= 1 && strings.EqualFold(s[len(s)-1:], "s"):
		number, scale = s[:len(s)-1], 1000000
	default:
		return 0, false
	}
	whole, fraction, hasPoint := strings.Cut(number, ".")
	allDigits := func(part string) bool {
		for i := 0; i < len(part); i++ {
			if part[i] < '0' || part[i] > '9' {
				return false
			}
		}
		return true
	}
	// A number is digits, digits "." digits, or "." digits: the fraction is
	// never empty, and there is at least one digit somewhere.
	if !allDigits(whole) || (hasPoint && (fraction == "" || !allDigits(fraction))) {
		return 0, false
	}
	if whole == "" && !hasPoint {
		return 0, false
	}
	var us uint64
	for i := 0; i < len(whole); i++ {
		digit := uint64(whole[i] - '0')
		if us > (MaxDelayUs-digit)/10 {
			return 0, false
		}
		us = us*10 + digit
	}
	if us > MaxDelayUs/scale {
		return 0, false
	}
	us *= scale
	// The fraction digits that name whole microseconds count; any other that
	// is not zero leaves a part of one, which rounds the delay up.
	place := scale / 10
	part := false
	for i := 0; i < len(fraction); i++ {
		if place == 0 {
			part = part || fraction[i] != '0'
			continue
		}
		add := uint64(fraction[i]-'0') * place
		if us > MaxDelayUs-add {
			return 0, false
		}
		us += add
		place /= 10
	}
	if part {
		if us == MaxDelayUs {
			return 0, false
		}
		us++
	}
	return us, true
}

// DelayOfUs is the wait of a delay of us microseconds (ParseDelayToUs): the
// delay itself, or the longest time.Duration where it holds no more, which no
// run outlives.
func DelayOfUs(us uint64) time.Duration {
	const most = uint64(math.MaxInt64 / int64(time.Microsecond))
	if us > most {
		return time.Duration(math.MaxInt64)
	}
	return time.Duration(us) * time.Microsecond
}

// delayTicksUs is the microseconds of the scheduler's clock a delay waits.
// The clock reads microseconds (SceClock), the unit a delay is read to, so a
// delay of 0.3ms waits 300 of them. A Duration finer than that is rounded up
// to the next microsecond, never down, since §scxml-6.2 delivers a delayed
// event no earlier than its delay.
func delayTicksUs(delay time.Duration) int64 {
	if delay <= 0 {
		return 0
	}
	ticks := delay / time.Microsecond
	if delay%time.Microsecond != 0 {
		ticks++
	}
	return int64(ticks)
}
