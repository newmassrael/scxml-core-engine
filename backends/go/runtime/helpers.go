// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

package sce

import (
	"fmt"
	"math"
	"os"
	"sort"
	"strings"
	"sync"
)

// ── Script engine helpers ──────────────────────────────────────────

// ScriptToBool converts a script engine result to a boolean, following SCXML
// truthiness rules (§scxml-B-2-3).
func ScriptToBool(value interface{}) bool {
	if value == nil {
		return false
	}
	switch v := value.(type) {
	case bool:
		return v
	case int64:
		return v != 0
	case float64:
		return v != 0
	case string:
		return v != ""
	case int:
		return v != 0
	default:
		return true
	}
}

// ToSlice attempts to convert a script value to a slice of interface{} values.
func ToSlice(value interface{}) ([]interface{}, bool) {
	if value == nil {
		return nil, false
	}
	if s, ok := value.([]interface{}); ok {
		return s, true
	}
	return nil, false
}

// ToWireString renders a value as the text a form-encoded §scxml-C-2 param
// carries.
//
// The BasicHTTP Event I/O Processor sends each <param> as one name=value pair,
// so the value crosses as *text* and the receiving end hands that text to
// _event.data — no script engine reads it at either end. That is why this is
// neither of the two serialisations beside it: [ScriptValueToJSON] would wrap a
// string in quotes that are not part of it, and an engine literal would put the
// sender's *language* on the wire, so one value read `nil` from this backend and
// the empty string from the C++ one.
//
// The rendering is ECMAScript's String(value) — §scxml-B-1 makes the data model
// ECMAScript — with the two amendments C++ ScriptResultUtils::resultToString
// already made: absence renders empty rather than as a word (§scxml-C-1), and a
// structured value renders as JSON, because a receiver that is not a script
// engine has no other reading of it.
func ToWireString(value interface{}) string {
	if value == nil {
		// §scxml-C-1: a value that is not there is the empty string, on the
		// wire as in a target expression.
		return ""
	}
	switch v := value.(type) {
	case bool:
		if v {
			return "true"
		}
		return "false"
	case int:
		return fmt.Sprintf("%d", v)
	case int64:
		return fmt.Sprintf("%d", v)
	case float64:
		// ECMAScript String(5) is "5"; a .0 tail is Go's spelling of the
		// number, not the document's.
		return NumberText(v)
	case string:
		// Already text. Quoting it here would deliver characters the document
		// never wrote, and the trim that used to undo such quotes ate the ones
		// the value itself carried.
		return v
	case []interface{}, map[string]interface{}:
		return ScriptValueToJSON(v)
	default:
		return fmt.Sprintf("%v", v)
	}
}

// ScriptValueToJSON serialises a value that leaves the ECMAScript data model.
//
// The clause cited in the body names JSON as that serialisation — it is what
// the BasicHTTP Event I/O Processor sends — and an event payload always leaves
// the data model: the reader is another dequeue, often another session, and in
// a mesh another process running another backend.
//
// The alternative would be an engine literal, and the difference is the point.
// Such a literal is *source*: reading it back needs an interpreter for the
// language the sender happened to be written in. That made `_event.data` mean
// one thing on a Lua backend and another on a JavaScript one, and made a
// payload executable at the receiving end. JSON is read by a parser.
//
// 1:1 port of the C++ `ScriptValueJson::append` in
// `sce/include/common/ScriptValueJson.h`. Object keys are sorted: Go map
// iteration order is deliberately randomised, and the wire form has to be
// byte-identical for equal content.
func ScriptValueToJSON(value interface{}) string {
	// §scxml-B-2-9: a value that has to leave the ECMAScript data model is
	// serialized to JSON, which reconstructs it in full rather than falling
	// back to a lossy platform format.
	if value == nil {
		// JSON has no `undefined`; the C++ port maps both to null.
		return "null"
	}
	switch v := value.(type) {
	case bool:
		if v {
			return "true"
		}
		return "false"
	case int:
		return fmt.Sprintf("%d", v)
	case int64:
		return fmt.Sprintf("%d", v)
	case float64:
		if math.IsNaN(v) || math.IsInf(v, 0) {
			// RFC 8259 has no spelling for either.
			return "null"
		}
		return NumberText(v)
	case string:
		return `"` + EscapeJSONString(v) + `"`
	case []interface{}:
		items := make([]string, len(v))
		for i, item := range v {
			items[i] = ScriptValueToJSON(item)
		}
		return "[" + strings.Join(items, ",") + "]"
	case map[string]interface{}:
		keys := make([]string, 0, len(v))
		for k := range v {
			keys = append(keys, k)
		}
		sort.Strings(keys)
		items := make([]string, 0, len(keys))
		for _, k := range keys {
			items = append(items, `"`+EscapeJSONString(k)+`":`+ScriptValueToJSON(v[k]))
		}
		return "{" + strings.Join(items, ",") + "}"
	default:
		return `"` + EscapeJSONString(fmt.Sprintf("%v", v)) + `"`
	}
}

// EscapeJSONString writes s as the body of a JSON string: escaped, unquoted.
//
// The one form SCE writes on every engine (ARCHITECTURE.md, "JSON Text
// (Single Source of Truth)"): `"` and `\` escaped, the five short forms
// \b \f \n \r \t, every other U+0000-U+001F as \u00xx in lowercase hex, and
// every other byte as it is. tests/json_text/string_escape.json holds the
// cases. Walked byte by byte, as the C++ core walks it, so a byte that is not
// UTF-8 passes as it came rather than as a replacement character.
func EscapeJSONString(s string) string {
	const hex = "0123456789abcdef"
	var b strings.Builder
	b.Grow(len(s))
	for i := 0; i < len(s); i++ {
		c := s[i]
		switch c {
		case '"':
			b.WriteString(`\"`)
		case '\\':
			b.WriteString(`\\`)
		case '\b':
			b.WriteString(`\b`)
		case '\f':
			b.WriteString(`\f`)
		case '\n':
			b.WriteString(`\n`)
		case '\r':
			b.WriteString(`\r`)
		case '\t':
			b.WriteString(`\t`)
		default:
			if c < 0x20 {
				b.WriteString(`\u00`)
				b.WriteByte(hex[c>>4])
				b.WriteByte(hex[c&0x0F])
			} else {
				b.WriteByte(c)
			}
		}
	}
	return b.String()
}

// EventDataParam is one evaluated `<send>` param, in document order.
type EventDataParam struct {
	Name  string
	Value interface{}
}

// WireParamsFromTypedParams renders the same once-evaluated params as the
// form parameters a transport takes.
//
// §scxml-6.2.3 evaluates a `<send>`'s arguments when the element is evaluated,
// once, so the map a BasicHTTP POST sends (§scxml-C-2) is a RENDERING of
// that evaluation rather than a second reading of the data model. The BasicHTTP
// arm used to re-read: it collected the namelist again with no error arm, so
// the two readings could only agree while nothing failed.
//
// A repeated name keeps every value in document order — a form parameter may
// repeat where a JSON key may not.
func WireParamsFromTypedParams(params []EventDataParam) map[string][]string {
	wire := make(map[string][]string, len(params))
	for _, p := range params {
		wire[p.Name] = append(wire[p.Name], ToWireString(p.Value))
	}
	return wire
}

// BuildJSONFromTypedParams builds the JSON `_event.data` a `<send>` ships.
//
// W3C test178: a name may repeat and every value must be delivered, so one
// occurrence is the value itself and more than one is an Array of them in
// document order — an object cannot hold one name twice.
// Names are sorted, matching the C++ `std::map` original and the Rust port,
// so the same params produce the same bytes on every backend.
//
// 1:1 port of C++ `EventDataHelper::buildJsonFromTypedParams`.
func BuildJSONFromTypedParams(params []EventDataParam) string {
	// §scxml-6.2: the `<param>` elements a `<send>` carries become the data
	// the receiving event exposes, evaluated at send time.
	grouped := make(map[string][]interface{})
	names := make([]string, 0, len(params))
	for _, p := range params {
		if _, seen := grouped[p.Name]; !seen {
			names = append(names, p.Name)
		}
		grouped[p.Name] = append(grouped[p.Name], p.Value)
	}
	sort.Strings(names)
	parts := make([]string, 0, len(names))
	for _, name := range names {
		values := grouped[name]
		published := ""
		if len(values) == 1 {
			published = ScriptValueToJSON(values[0])
		} else {
			items := make([]string, len(values))
			for i, v := range values {
				items[i] = ScriptValueToJSON(v)
			}
			published = "[" + strings.Join(items, ",") + "]"
		}
		parts = append(parts, `"`+EscapeJSONString(name)+`":`+published)
	}
	return "{" + strings.Join(parts, ",") + "}"
}

// LoadFileContent loads file content for datamodel src attributes (§scxml-5.3.1).
// Supports "file:" prefix (strips it) and relative paths.
func LoadFileContent(path string) (string, error) {
	// §scxml-5.3.1: Strip "file:" prefix
	filePath := path
	if strings.HasPrefix(filePath, "file:") {
		filePath = filePath[5:]
	}
	data, err := os.ReadFile(filePath)
	if err != nil {
		return "", err
	}
	return string(data), nil
}

// QuoteLuaString wraps a string in Lua-safe quotes with escaping.
func QuoteLuaString(s string) string {
	escaped := strings.ReplaceAll(s, `\`, `\\`)
	escaped = strings.ReplaceAll(escaped, `"`, `\"`)
	escaped = strings.ReplaceAll(escaped, "\n", `\n`)
	escaped = strings.ReplaceAll(escaped, "\r", `\r`)
	return `"` + escaped + `"`
}

// §scxml-5.3.2: InitializeVariableFromContent initializes a datamodel variable
// from the in-line children of its `<data>` (or loaded content).
// Matches Rust sce_rust_runtime::helpers::datamodel_init::initialize_variable.
// Tries: direct Lua eval → JSON.parse → whitespace-normalized string.
func InitializeVariableFromContent(se IScriptEngine, sessionID, varID, content string) {
	trimmed := strings.TrimSpace(content)
	if trimmed == "" {
		_ = se.SetVariable(sessionID, varID, nil)
		return
	}

	// §scxml-B-2: XML content -> DOM object with getElementsByTagName/getAttribute
	if strings.HasPrefix(trimmed, "<") {
		_ = se.SetVariableAsDOM(sessionID, varID, trimmed)
		return
	}

	// Try evaluating as Lua expression
	if result, err := se.EvaluateExpression(sessionID, trimmed); err == nil {
		_ = se.SetVariable(sessionID, varID, result)
		return
	}

	// §scxml-B-2 test 446: Try JSON.parse for JSON content
	if strings.HasPrefix(trimmed, "[") || strings.HasPrefix(trimmed, "{") {
		jsonExpr := varID + " = " + LanguageObject(se, "JSON") + ".parse(" + QuoteLuaString(trimmed) + ")"
		if err := se.ExecuteScript(sessionID, jsonExpr); err == nil {
			return
		}
	}

	// §scxml-B-2 test 558: Fall back to whitespace-normalized string
	normalized := strings.Join(strings.Fields(trimmed), " ")
	_ = se.SetVariable(sessionID, varID, normalized)
}

// IsValidIdentifier checks if a name is a valid Lua/ECMAScript identifier
// (§scxml-4.6: foreach item must be a valid location expression).
func IsValidIdentifier(name string) bool {
	if len(name) == 0 {
		return false
	}
	for i, c := range name {
		if i == 0 {
			if !((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_') {
				return false
			}
		} else {
			if !((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_') {
				return false
			}
		}
	}
	return true
}

// ── Parent event ───────────────────────────────────────────────────

// ParentEvent represents an event sent from child to parent (§scxml-6.4).
type ParentEvent struct {
	Name string
	Data string
}

// ParentEventQueue holds the events a child has sent its parent until the
// parent drains them (§scxml-6.4: they are the parent's external events
// from the moment they are sent). It is unbounded and keeps send order.
//
// It used to be a `chan ParentEvent` buffered at 100, written with a
// blocking send. The child runs on the parent's goroutine, so nothing can
// drain the channel while the child is running: the 101st event a child sent
// in one tick blocked forever and the whole engine stopped. A slice behind a
// mutex is the shape the Rust runtime has (`Arc<Mutex<VecDeque>>`), and the
// only bound on it is memory, as for every other queue here.
type ParentEventQueue struct {
	mu     sync.Mutex
	events []ParentEvent
}

// NewParentEventQueue returns an empty queue.
func NewParentEventQueue() *ParentEventQueue {
	return &ParentEventQueue{}
}

// Push appends one event. It never blocks.
func (q *ParentEventQueue) Push(ev ParentEvent) {
	q.mu.Lock()
	q.events = append(q.events, ev)
	q.mu.Unlock()
}

// Len is how many events wait in the queue.
func (q *ParentEventQueue) Len() int {
	q.mu.Lock()
	defer q.mu.Unlock()
	return len(q.events)
}

// Drain removes and returns every queued event, oldest first.
func (q *ParentEventQueue) Drain() []ParentEvent {
	q.mu.Lock()
	out := q.events
	q.events = nil
	q.mu.Unlock()
	return out
}

// PayloadReading is which reading of §scxml-B-2-8-1 a payload actually got.
//
// The clause gives _event.data three readings and no fourth: content the
// processor can interpret as XML becomes a DOM, content it can interpret as a
// value becomes that value, and "otherwise, the Processor MUST treat the
// content as a space-normalized string literal". Every engine here walks that
// ladder, and until now every engine dropped which rung it landed on.
//
// Dropping it is what makes a lost payload silent. Measured 2026-08-22 on
// three independent Lua implementations (mlua, go-lua and Lua 5.4), a host
// that hands over {["milestone"]="refined"} — Lua's own table syntax — gets
// the third rung, and a document that then reads _event.data.milestone assigns
// nothing. In the worked supervision loop that emptied start_prompt as well,
// so the restarted session was primed with an empty string and the run
// converged anyway. Nothing failed; the information stopped existing.
//
// PayloadUndecodable is the one a host acts on, and it is not the engine
// guessing from a leading brace: the script engine reports it because it
// ATTEMPTED a structured read and that read failed, which is a fact only the
// ladder holds.
//
// Cross-language siblings: SCE::PayloadReading (C++) and
// sce_rust_runtime::PayloadReading.
type PayloadReading int

const (
	// PayloadAbsent means the event carried no payload, so no rung applies.
	PayloadAbsent PayloadReading = iota
	// PayloadDom is rung one: read as an XML document, bound as a DOM.
	PayloadDom
	// PayloadStructured is rung two: read as a value, bound as that value.
	PayloadStructured
	// PayloadText is rung three, and nothing suggested the content was
	// structured. A <content> element holding prose lands here, and that is
	// correct — W3C test 562 pins it.
	PayloadText
	// PayloadUndecodable is rung three, taken AFTER a structured read was
	// attempted and failed. The payload announced itself as structure and the
	// datamodel could not read it, so _event.data holds the raw characters and
	// every _event.data.<field> the document reads is empty.
	PayloadUndecodable
)

// PayloadReadingOfText answers which third-rung reading a payload that fell
// through to text deserves.
//
// The clause treats prose and a malformed object identically — both are
// "otherwise" — and a host does not. This is the one place that rule is
// written, so the ladder's implementations mirror a definition instead of each
// deciding for itself what "looks structured" means.
//
// The test is the opening character, and deliberately only { and [. A number,
// a bare word or a quoted string is what an author writes in a <content>
// element, and W3C test 562 requires those to arrive as text without
// complaint; an object or an array is what a host CONSTRUCTS, and nobody
// constructs one by accident. Widening this to "anything not obviously prose"
// would report the ladder working as a defect, which is the failure that gets
// a diagnostic ignored.
func PayloadReadingOfText(payload string) PayloadReading {
	trimmed := strings.TrimLeft(payload, " \t\n\r\f\v")
	if strings.HasPrefix(trimmed, "{") || strings.HasPrefix(trimmed, "[") {
		return PayloadUndecodable
	}
	return PayloadText
}

// SetCurrentEventArgs is the parameter object for the §scxml-5.10
// IScriptEngine.SetCurrentEvent boundary. Bundles the seven _event.*
// metadata fields (name + 6 metadata) that every script engine impl
// must surface before guard evaluation / action execution. Cross-language
// siblings: SCE::SetCurrentEventArgs (C++) and SetCurrentEventArgs
// (Rust / Kotlin / Python).
type SetCurrentEventArgs struct {
	Name       string
	Data       string
	Type       string
	SendID     string
	Origin     string
	OriginType string
	InvokeID   string
}

// ── Script engine global registry ──────────────────────────────────
//
// IScriptEngine is the interface for script engine implementations.
// This is the minimal interface that generated code and LuaEngine actually use.
// The full Rust IScriptEngine has more methods; we add them as needed.
type IScriptEngine interface {
	// Lifecycle
	Initialize() error
	Shutdown()
	CreateSession(sessionID string) error
	DestroySession(sessionID string)
	HasSession(sessionID string) bool

	// Core execution
	ExecuteScript(sessionID, script string) error
	EvaluateExpression(sessionID, expr string) (interface{}, error)

	// Variable management
	SetVariable(sessionID, name string, value interface{}) error
	GetVariable(sessionID, name string) (interface{}, error)
	HasVariable(sessionID, name string) bool

	// SCXML-specific
	// SetupSystemVariables binds _sessionid / _name / _ioprocessors
	// (§scxml-5.10). The descriptors arrive fully resolved from
	// BuildIoProcessors; an implementation files each one under its name with
	// its location and invents neither, so _ioprocessors reads identically
	// whichever engine backs the session.
	SetupSystemVariables(sessionID, sessionName string, ioProcessors []IoProcessorDescriptor) error
	// SetCurrentEvent binds _event and answers which rung of §scxml-B-2-8-1
	// the payload got. The implementation is walking that ladder either way,
	// and the rung is the one fact about a delivered event that nothing else
	// can recover afterwards — see PayloadReading. An implementation that
	// binds no payload returns PayloadAbsent; one that cannot tell the rungs
	// apart must not guess, because a wrong PayloadUndecodable is a host
	// chasing a payload that arrived intact.
	SetCurrentEvent(sessionID string, args SetCurrentEventArgs) (PayloadReading, error)
	SetStateQueryCallback(sessionID string, cb func(stateID string) bool)

	// §scxml-B-2: Set a variable as an XML DOM object with getElementsByTagName/getAttribute methods.
	// Matches C++ setVariableAsDOM / Rust set_variable_as_dom.
	SetVariableAsDOM(sessionID, name, xmlContent string) error

	// Global functions
	RegisterGlobalFunction(name string, fn func(args ...interface{}) (interface{}, error))
}

// LanguageObjectHolder is what an IScriptEngine also answers when it holds the
// objects of its language that text composed around an expression reads (the
// JSON of JSON.stringify(x)) under a name of its own. A document's variable is
// a global of the session under its id, and an id may be JSON, so
// JSON.stringify(x) would ask the variable. The shared Lua runtime
// (sce/include/scripting/ecma_semantics.lua) holds the objects as members of
// _sce_engine when a session is made, and no variable's id begins with "_";
// an engine that loads it answers that name. An engine that does not
// implement this reads the objects by their own names. Matches C++
// IScriptEngine::heldLanguageObjects and Rust held_language_objects.
type LanguageObjectHolder interface {
	HeldLanguageObjects() string
}

// LanguageObject is the object of the engine's language named object, read
// where the engine holds it: a member of the name it answers, or the object's
// own name where it answers none.
func LanguageObject(engine IScriptEngine, object string) string {
	if holder, ok := engine.(LanguageObjectHolder); ok {
		if held := holder.HeldLanguageObjects(); held != "" {
			return held + "." + object
		}
	}
	return object
}
