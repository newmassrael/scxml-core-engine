// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

// Package scelua provides a Lua 5.2 script engine for sce-go-runtime.
//
// 1:1 port of Rust sce-rust-lua (backends/rust/lua/src/lib.rs). Uses the pure-Go
// Shopify/go-lua library for Lua 5.2 embedding (no CGo required).
//
// Each state machine gets its own Lua session (isolated L state) via
// CreateSession/DestroySession. The system variables (_sessionid, _name,
// _ioprocessors, _event) are bound only through the shared
// `_scxml_bind_system`, which makes them read-only (§scxml-5.10).
package scelua

import (
	_ "embed"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"strings"
	"sync"

	lua "github.com/Shopify/go-lua"
	sce "github.com/newmassrael/sce-go-runtime"
)

//go:embed json_builtins.lua
var jsonBuiltinsLua string

// W3C SCXML B.2 ECMAScript operator semantics. Byte copy of
// sce/include/scripting/ecma_semantics.lua — `go:embed` cannot reach
// outside the module, the same reason json_builtins.lua is copied here.
// `shared_lua_assets_are_byte_identical` fails if the copies drift.
//
//go:embed ecma_semantics.lua
var ecmaSemanticsLua string

// session holds per-state-machine Lua state.
type session struct {
	l            *lua.State
	declaredVars map[string]bool
	stateQueryCB func(string) bool
}

// LuaEngine implements sce.IScriptEngine using Shopify/go-lua.
type LuaEngine struct {
	mu       sync.Mutex
	sessions map[string]*session
	globals  map[string]func(args ...interface{}) (interface{}, error)
}

// NewLuaEngine creates a new Lua script engine.
func NewLuaEngine() *LuaEngine {
	return &LuaEngine{
		sessions: make(map[string]*session),
		globals:  make(map[string]func(args ...interface{}) (interface{}, error)),
	}
}

func (e *LuaEngine) Initialize() error {
	return nil
}

func (e *LuaEngine) Shutdown() {
	e.mu.Lock()
	defer e.mu.Unlock()
	for id := range e.sessions {
		delete(e.sessions, id)
	}
}

func (e *LuaEngine) CreateSession(sessionID string) error {
	e.mu.Lock()
	defer e.mu.Unlock()

	l := lua.NewState()
	lua.OpenLibraries(l)
	// go-lua defines `math.huge` as the largest finite double
	// (`math.MaxFloat64`), where Lua 5.2 defines it as HUGE_VAL. The shared
	// Lua names the infinity by it (`String(Infinity)`, `ToUint32`,
	// `parseFloat("Infinity")`), so with go-lua's value an infinity went
	// through as an ordinary number and the largest finite double was spelled
	// as one: a number is Infinity here only if it is.
	l.Global("math")
	l.PushNumber(math.Inf(1))
	l.SetField(-2, "huge")
	l.Pop(1)

	sess := &session{
		l:            l,
		declaredVars: make(map[string]bool),
	}

	// W3C SCXML B.2: the ECMAScript operators and library Lua does not
	// share, from the same shared source every other backend loads. Written
	// to be Lua 5.2 compatible precisely because go-lua is: it has no
	// bitwise operators at all, so the bit helpers there are arithmetic.
	//
	// This engine used to define `_scxml_truthy`, `_typeof`, `_isArray`,
	// `_indexOf`, `_concat`, `parseInt` and `parseFloat` here in Go, one
	// implementation among six. Measured 2026-08-16 against the shared
	// ECMA-262 table: two of them had no Array branch at all, so
	// `[1,2,3].indexOf(2)` answered -1 and `[].concat(a, [4])` answered ""
	// on this backend and nowhere else — with the W3C suite green, because
	// no fixture in it asks. They are in ecma_semantics.lua now.
	//
	// A chunk that does not load fails the creation as the `library` step
	// (docs/adr/0096), and the session is not kept: it is filed below only
	// once every chunk loaded.
	if err := lua.DoString(l, ecmaSemanticsLua); err != nil {
		return &sce.ScriptLibraryNotLoaded{Library: "ECMAScript semantics", Err: err}
	}

	// Load JSON builtins from shared source (JSON.stringify works in go-lua)
	if err := lua.DoString(l, jsonBuiltinsLua); err != nil {
		return &sce.ScriptLibraryNotLoaded{Library: "JSON builtins", Err: err}
	}

	// Override JSON.parse with Go-native implementation (go-lua lacks string.gsub
	// which the Lua-based JSON.parse needs).
	e.registerNativeJSONParse(sess)

	e.sessions[sessionID] = sess
	return nil
}

func (e *LuaEngine) DestroySession(sessionID string) {
	e.mu.Lock()
	defer e.mu.Unlock()
	delete(e.sessions, sessionID)
}

func (e *LuaEngine) HasSession(sessionID string) bool {
	e.mu.Lock()
	defer e.mu.Unlock()
	_, ok := e.sessions[sessionID]
	return ok
}

// The engine answers where it holds the objects of its language.
var _ sce.LanguageObjectHolder = (*LuaEngine)(nil)

// HeldLanguageObjects is the table the shared ecma_semantics.lua holds Lua's
// library and JSON under, which every session of this engine loads.
func (e *LuaEngine) HeldLanguageObjects() string {
	return "_sce_engine"
}

func (e *LuaEngine) getSession(sessionID string) (*session, error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	sess, ok := e.sessions[sessionID]
	if !ok {
		return nil, fmt.Errorf("session not found: %s", sessionID)
	}
	return sess, nil
}

func (e *LuaEngine) ExecuteScript(sessionID, script string) error {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return err
	}
	// A failed chunk leaves its error object on the stack, and a chunk that
	// returns leaves what it returned. A refused write to a system variable
	// (§scxml-5.10) is a failure a document can repeat once per event, so the
	// stack is put back either way rather than left to grow.
	top := sess.l.Top()
	err = lua.DoString(sess.l, script)
	sess.l.SetTop(top)
	return err
}

func (e *LuaEngine) EvaluateExpression(sessionID, expr string) (interface{}, error) {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return nil, err
	}

	// W3C SCXML: Detect undeclared simple variable references (C++ LuaEngine parity).
	// JavaScript throws ReferenceError for undeclared variables; Lua silently returns nil.
	if isUndeclaredSimpleVariable(expr, sess) {
		return nil, fmt.Errorf("ReferenceError: %s is not defined", expr)
	}

	// Wrap expression in "return" statement for evaluation
	top := sess.l.Top()
	script := "return " + expr
	if err := lua.DoString(sess.l, script); err != nil {
		sess.l.SetTop(top)
		return nil, err
	}

	// The chunk may return more than one value; the first is the answer.
	sess.l.SetTop(top + 1)
	return e.popGoValue(sess.l)
}

func (e *LuaEngine) SetVariable(sessionID, name string, value interface{}) error {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return err
	}
	e.pushGoValue(sess.l, value)
	if err := setDocumentGlobal(sess.l, name); err != nil {
		return err
	}
	sess.declaredVars[name] = true
	return nil
}

func (e *LuaEngine) GetVariable(sessionID, name string) (interface{}, error) {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return nil, err
	}
	sess.l.Global(name)
	return e.popGoValue(sess.l)
}

func (e *LuaEngine) HasVariable(sessionID, name string) bool {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return false
	}
	return sess.declaredVars[name]
}

func (e *LuaEngine) SetupSystemVariables(sessionID, sessionName string, ioProcessors []sce.IoProcessorDescriptor) error {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return err
	}
	// §scxml-5.10: the system variables, bound read-only. They used to be set
	// as ordinary globals, so `_sessionid = 'x'` from a script changed the
	// session id the document reads; a write now fails, and the failure is the
	// script's (tests/ecmascript/system_variable_writes.json).
	sess.l.PushString(sessionID)
	if err := bindSystemVariable(sess.l, "_sessionid"); err != nil {
		return err
	}
	sess.l.PushString(sessionName)
	if err := bindSystemVariable(sess.l, "_name"); err != nil {
		return err
	}
	// W3C SCXML C.1.1 / C.2.3: one entry per processor the deployment
	// supports, each with a location field holding the address that reaches
	// this session through it. Names and locations are decided by
	// BuildIoProcessors, so this engine's view of _ioprocessors matches every
	// other backend's.
	ioTable := make(map[string]interface{}, len(ioProcessors))
	for _, processor := range ioProcessors {
		ioTable[processor.Name] = map[string]interface{}{
			"location": processor.Location,
		}
	}
	e.pushGoValue(sess.l, ioTable)
	if err := bindSystemVariable(sess.l, "_ioprocessors"); err != nil {
		return err
	}
	sess.declaredVars["_event"] = true
	sess.declaredVars["_sessionid"] = true
	sess.declaredVars["_name"] = true
	sess.declaredVars["_ioprocessors"] = true
	return nil
}

func (e *LuaEngine) SetCurrentEvent(sessionID string, args sce.SetCurrentEventArgs) (sce.PayloadReading, error) {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return sce.PayloadAbsent, err
	}

	// Which rung of the ladder below this payload ends up on. Recorded as the
	// walk happens rather than re-derived afterwards: only the code that
	// ATTEMPTED a structured read knows whether it attempted one, and a caller
	// re-guessing from a leading brace would call a payload undecodable that
	// the ladder never tried to decode.
	reading := sce.PayloadAbsent

	// W3C SCXML 5.10: Create _event table
	sess.l.NewTable()

	sess.l.PushString(args.Name)
	sess.l.SetField(-2, "name")

	if args.Data != "" {
		trimmed := strings.TrimSpace(args.Data)
		// W3C SCXML B.2: XML data -> DOM object (test 561).
		//
		// The leading `<` is a GUESS about which reading applies, not the
		// reading itself. §scxml-B-2-8-1 conditions this rung on the content
		// being one — "if the Processor can interpret the content as a valid
		// XML document, it MUST create the corresponding DOM structure" — and
		// closes with "Otherwise, the Processor MUST treat the content as a
		// space-normalized string literal". So a guess that turns out wrong
		// falls through to the rungs below rather than answering nil, which is
		// what this did until the repository started sending `error.*`
		// messages that name the failing construct: `<assign> to detail
		// failed` opens with `<` and is not a document.
		if strings.HasPrefix(trimmed, "<") && e.pushDOMTable(sess, args.Data) {
			sess.l.SetField(-2, "data")
			reading = sce.PayloadDom
		} else {
			// §scxml-B-2-8-1 gives `_event.data` three readings and no
			// fourth: XML becomes a DOM, JSON becomes the value, and
			// anything else becomes a space-normalized string. There used to
			// be a rung above these two — `lua.DoString("return "+data)`,
			// running the payload as Lua source before anything looked at it
			// — and it decided all three of the following, measured
			// 2026-08-17 on the sibling Rust engine that had the same rung:
			//
			//   * `2 + 3` from a host arrived as the number 5, and as the
			//     string "2 + 3" on the cpp and Rhino engines that read the
			//     clause instead. One payload, two answers.
			//   * a payload `(function() ... end)()` RAN, in the session's
			//     own globals. `_event.data` is the one field an SCXML
			//     document takes from outside itself.
			//   * it was load-bearing: `<send>` shipped `_scxml_params({...})`
			//     — Lua source — so this rung was the deserializer.
			//
			// The sender now ships JSON (§scxml-B-2-9: data that leaves the
			// data model is serialized to JSON), which is what the cpp engine
			// has always shipped, so the two rungs the clause names are the
			// two that are here.
			if jsonVal, ok := decodeJSON(args.Data); ok {
				pushJSONValue(sess.l, jsonVal)
				sess.l.SetField(-2, "data")
				reading = sce.PayloadStructured
			} else {
				// W3C SCXML B.2 test 562: Fall back to whitespace-normalized string
				normalized := strings.Join(strings.Fields(args.Data), " ")
				sess.l.PushString(normalized)
				sess.l.SetField(-2, "data")
				// Which of the two third-rung readings this is. The clause
				// treats them the same and a host does not: prose arriving as
				// text is the ladder working, and a payload that opened with a
				// brace and would not parse is a payload whose fields have
				// just stopped existing. Only this branch knows the
				// difference, because only this branch tried.
				reading = sce.PayloadReadingOfText(args.Data)
			}
		}
	} else {
		// W3C SCXML 5.10.1: an event carrying no data leaves this field
		// undefined, which in a Lua session is nil. It used to be pushed as the
		// empty STRING, and the difference is not cosmetic: Lua gives strings a
		// metatable, so `_event.data.done` on a string answers nil instead of
		// failing, and a `cond` reading a field off a payload that never arrived
		// evaluates to false rather than raising `error.execution`.
		//
		// W3C SCXML 5.9.1 has a failed `cond` raise and be treated as false, so
		// on every other engine — the C++ Lua one pushes nil here, the C++
		// ECMAScript one JS_UNDEFINED and the Rust one leaves the field unset —
		// a host can COUNT the difference between "the verdict said no" and "the
		// verdict never carried one". Answering "" made those two identical from
		// the configuration, from the datamodel and from the counters, which is
		// the shape a supervising loop cannot recover from: it never converges
		// and nothing says why. Measured 2026-08-25 by the Go channel of
		// `examples/ai_loop/ai_loop.scxml`, whose Rust and C++ channels both
		// counted the error this one silently swallowed.
		sess.l.PushNil()
		sess.l.SetField(-2, "data")
	}

	sess.l.PushString(args.Type)
	sess.l.SetField(-2, "type")

	// §scxml-5.10.1 has the Processor leave four fields blank: `sendid` when
	// the sender named none, `origin` and `origintype` for internal and
	// platform events, `invokeid` when no invoked process returned the event.
	// §scxml-B-2-8 makes blank ECMAScript undefined, not the empty string, and
	// a Lua session holds undefined as nil. SetCurrentEventArgs carries "none"
	// as the empty string, so an empty field is left unset here, and
	// `_event.sendid === ''` answers false for an event whose sender named no
	// id (tests/ecmascript/event_blank_fields.json).
	//
	// All four used to be pushed as "" whatever the event, `origin` and
	// `origintype` so that `targetexpr="_event.origin"` read a string (test
	// 336). That test reads the origin of an event the session sent itself,
	// which carries its origin, so it never needed the blank one to be a
	// string.
	for _, field := range [...]struct{ name, value string }{
		{"sendid", args.SendID},
		{"origin", args.Origin},
		{"origintype", args.OriginType},
		{"invokeid", args.InvokeID},
	} {
		if field.value == "" {
			continue
		}
		sess.l.PushString(field.value)
		sess.l.SetField(-2, field.name)
	}

	// §scxml-5.10, §scxml-B-2-8: `_event` is bound as a read-only view of the
	// table just built, so neither a field nor the variable can be replaced by
	// a script. `_event.data` holds the payload itself, which stays writable
	// inside (the shared table's `about` says why).
	if err := bindSystemVariable(sess.l, "_event"); err != nil {
		return sce.PayloadAbsent, err
	}
	return reading, nil
}

// pushDOMTable parses xml into a full DOM tree and pushes a Lua table
// onto the stack whose three methods (getElementsByTagName /
// getAttribute / getTagName) dispatch through the parsed tree.  Each
// method is a closure that captures (*XmlDoc, nodeID), which keeps the
// arena alive for as long as any Lua reference exists — equivalent to
// cpp's `shared_ptr<XMLElement>` semantics and Rust's `Arc<XmlDoc>`
// UserData.  Mirrors cpp `LuaDOMBinding::pushDOMObject`
// (sce/src/scripting/LuaDOMBinding.cpp:74).
//
// Reports whether the content WAS a document, and pushes nothing when it was
// not.  It used to push nil and say nothing, which could only serve one of its
// two callers: the `<data>` path wants the variable left unbound, and the
// `_event.data` path has readings below this one.  §scxml-B-2-8-1 conditions
// the DOM reading on the content being valid XML and closes with "Otherwise,
// the Processor MUST treat the content as a space-normalized string literal",
// so a payload that merely opens with `<` must fall through rather than
// arrive as nil.
func (e *LuaEngine) pushDOMTable(sess *session, xml string) bool {
	doc := ParseXml(xml)
	if !doc.IsValid() {
		return false
	}
	e.pushDOMNode(sess, doc, doc.Root, true)
	return true
}

// pushDOMNode pushes a Lua handle for a single tree node (document or
// element).  `isDocument` toggles cpp `XMLDocument`-vs-`XMLElement`
// semantics: getElementsByTagName recurses from the root inclusively
// for documents, descends into children only for elements.
//
// §scxml-B-2-1 obliges the Processor to create "the corresponding DOM
// structure", so the handle carries DOM Level 1 Core's read surface and
// not only the calls the W3C IRP suite happens to read.  The members are
// served by an `__index` function rather than set as fields, and they
// have to be: `parentNode` and `childNodes` point at each other, so
// materialising either eagerly would walk the tree until the stack ran
// out.  The closure captures (*XmlDoc, nodeID), which keeps the arena
// alive for as long as any Lua reference exists — equivalent to cpp's
// `shared_ptr` and Rust's `Arc<XmlDoc>`.
func (e *LuaEngine) pushDOMNode(sess *session, doc *XmlDoc, nodeID int, isDocument bool) {
	l := sess.l
	l.NewTable() // the handle: identity lives in the metatable's closure

	l.NewTable() // its metatable
	l.PushGoFunction(func(l *lua.State) int {
		key, _ := l.ToString(2)
		switch key {
		// ── methods ──
		//
		// Pushed as closures on demand, and each reads its argument at
		// stack index 2 because a document writes `d:getAttribute(x)`:
		// the transformer lowers the DOM vocabulary to a colon call, so
		// the handle itself arrives as argument 1.
		case "getElementsByTagName":
			l.PushGoFunction(func(l *lua.State) int {
				tag, _ := l.ToString(2)
				var ids []int
				if isDocument {
					ids = doc.GetElementsByTagName(tag)
				} else {
					ids = doc.GetElementsByTagNameFrom(nodeID, tag)
				}
				e.pushDOMNodeList(sess, doc, ids)
				return 1
			})
		case "getAttribute":
			l.PushGoFunction(func(l *lua.State) int {
				attrName, _ := l.ToString(2)
				l.PushString(doc.GetAttribute(nodeID, attrName))
				return 1
			})
		case "hasAttribute":
			l.PushGoFunction(func(l *lua.State) int {
				attrName, _ := l.ToString(2)
				l.PushBoolean(doc.HasAttribute(nodeID, attrName))
				return 1
			})
		case "getTagName":
			l.PushGoFunction(func(l *lua.State) int {
				l.PushString(doc.GetTagName(nodeID))
				return 1
			})
		case "hasChildNodes":
			l.PushGoFunction(func(l *lua.State) int {
				// A document always has one child: its document element.
				l.PushBoolean(isDocument || doc.FirstChild(nodeID) != xmlNoChild)
				return 1
			})

		// ── the Node interface, as properties ──
		case "nodeType":
			if isDocument {
				l.PushInteger(DomNodeTypeDocument)
			} else {
				l.PushInteger(doc.NodeType(nodeID))
			}
		case "nodeName":
			if isDocument {
				l.PushString("#document")
			} else {
				l.PushString(doc.NodeName(nodeID))
			}
		// DOM Level 1 Core gives an element and a document a null
		// nodeValue; `data` is CharacterData's own name for the value.
		case "nodeValue", "data":
			if isDocument || !doc.HasNodeValue(nodeID) {
				l.PushNil()
			} else {
				l.PushString(doc.NodeValue(nodeID))
			}
		case "tagName":
			if !isDocument && doc.HasNodeValue(nodeID) {
				l.PushNil() // character data has no tag name
			} else {
				l.PushString(doc.GetTagName(nodeID))
			}
		case "textContent":
			l.PushString(doc.TextContent(nodeID))
		case "childNodes":
			if isDocument {
				e.pushDOMNodeList(sess, doc, []int{nodeID})
			} else {
				e.pushDOMNodeList(sess, doc, doc.ChildIDs(nodeID))
			}
		case "firstChild":
			if isDocument {
				e.pushDOMNode(sess, doc, nodeID, false)
			} else {
				e.pushDOMNodeOrNil(sess, doc, doc.FirstChild(nodeID))
			}
		case "lastChild":
			if isDocument {
				e.pushDOMNode(sess, doc, nodeID, false)
			} else {
				e.pushDOMNodeOrNil(sess, doc, doc.LastChild(nodeID))
			}
		case "nextSibling":
			if isDocument {
				l.PushNil()
			} else {
				e.pushDOMNodeOrNil(sess, doc, doc.NextSibling(nodeID))
			}
		case "previousSibling":
			if isDocument {
				l.PushNil()
			} else {
				e.pushDOMNodeOrNil(sess, doc, doc.PreviousSibling(nodeID))
			}
		case "parentNode":
			switch {
			case isDocument:
				l.PushNil()
			case doc.Parent(nodeID) == xmlNoChild:
				// The document element's parent is the document — DOM
				// Level 1 Core 1.3 — which is the handle the variable
				// already holds.
				e.pushDOMNode(sess, doc, nodeID, true)
			default:
				e.pushDOMNode(sess, doc, doc.Parent(nodeID), false)
			}
		// Only the document handle carries documentElement, which is how
		// a document can tell the two kinds apart without nodeType.
		case "documentElement":
			if isDocument {
				e.pushDOMNode(sess, doc, nodeID, false)
			} else {
				l.PushNil()
			}
		default:
			l.PushNil()
		}
		return 1
	})
	l.SetField(-2, "__index")
	l.SetMetaTable(-2)
}

// pushDOMNodeList pushes a NodeList: a 1-based Lua array, because the
// frontend rewrites `[0]` to `[1]` and `length` to Lua's `#`.  That is
// also why `item(i)` is refused by the frontend rather than implemented
// here — a host-language array has no receiver for it to bind.
func (e *LuaEngine) pushDOMNodeList(sess *session, doc *XmlDoc, ids []int) {
	sess.l.NewTable()
	for i, id := range ids {
		e.pushDOMNode(sess, doc, id, false)
		sess.l.RawSetInt(-2, i+1)
	}
}

func (e *LuaEngine) pushDOMNodeOrNil(sess *session, doc *XmlDoc, nodeID int) {
	if nodeID == xmlNoChild {
		sess.l.PushNil()
		return
	}
	e.pushDOMNode(sess, doc, nodeID, false)
}

// SetVariableAsDOM sets a variable as an XML DOM table with getElementsByTagName/getAttribute methods.
// W3C SCXML B.2: XML content in <data> elements must be assigned as DOM structures.
// Matches C++ setVariableAsDOM / Rust set_variable_as_dom.
func (e *LuaEngine) SetVariableAsDOM(sessionID, name, xmlContent string) error {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return err
	}
	// A caller that already decided the content is a document, so a refusal
	// leaves the variable unbound exactly as before.
	if !e.pushDOMTable(sess, xmlContent) {
		sess.l.PushNil()
	}
	if err := setDocumentGlobal(sess.l, name); err != nil {
		return err
	}
	sess.declaredVars[name] = true
	return nil
}

func (e *LuaEngine) RegisterGlobalFunction(name string, fn func(args ...interface{}) (interface{}, error)) {
	e.mu.Lock()
	defer e.mu.Unlock()
	e.globals[name] = fn
}

func (e *LuaEngine) SetStateQueryCallback(sessionID string, cb func(stateID string) bool) {
	sess, err := e.getSession(sessionID)
	if err != nil {
		return
	}

	sess.stateQueryCB = cb

	// Register In() function in Lua
	sess.l.PushGoFunction(func(l *lua.State) int {
		stateID, ok := l.ToString(1)
		if !ok {
			l.PushBoolean(false)
			return 1
		}
		l.PushBoolean(cb(stateID))
		return 1
	})
	sess.l.SetGlobal("In")
}

// ── Internal helpers ───────────────────────────────────────────────

// bindSystemVariable binds the §scxml-5.10 system variable name to the value
// on top of the stack, and pops it.
//
// The binding is the shared `_scxml_bind_system` of ecma_semantics.lua, which
// CreateSession loads before any session can be asked for one: one
// implementation of what is read-only, for every Lua engine. An ordinary
// global set of one of these names is refused by that file, so this is the
// only way the engine can bind one. The call is protected, so a refusal comes
// back as an error rather than a Go panic.
func bindSystemVariable(l *lua.State, name string) error {
	l.Global("_scxml_bind_system")
	l.Insert(-2) // binder, value
	l.PushString(name)
	l.Insert(-2) // binder, name, value
	if err := l.ProtectedCall(2, 0, 0); err != nil {
		l.Pop(1) // the error object
		return fmt.Errorf("cannot bind the system variable %s: %w", name, err)
	}
	return nil
}

// setDocumentGlobal assigns the value on top of the stack to the global name,
// and pops it.
//
// The name is one a document chose — a `<data>` id, a `<foreach>` item — and
// the globals refuse a write of a system variable's name (§scxml-5.10), so the
// assignment can raise. `SetGlobal` raises by panicking when no protected call
// is running, so it runs inside one and the refusal is this call's error.
func setDocumentGlobal(l *lua.State, name string) error {
	l.PushGoFunction(func(l *lua.State) int {
		l.SetGlobal(name)
		return 0
	})
	l.Insert(-2) // setter, value
	if err := l.ProtectedCall(1, 0, 0); err != nil {
		l.Pop(1) // the error object
		return err
	}
	return nil
}

// popGoValue converts the value on top of the stack to a Go value, and pops
// it.
//
// A value that opens a table inside sce.JSONMaxDepth others, as one that holds
// itself does, is an error: a value leaves its session to become JSON text or
// another session's data, and no runtime reads either back past the bound
// (docs/adr/0246, D2).
//
// Converting a table asks its metamethods — `__len`, `__index`, `__pairs` —
// because a system variable is a read-only view whose own table is empty, and
// a metamethod can raise. The conversion runs inside a protected call, so a
// raise is this call's error rather than a Go panic.
func (e *LuaEngine) popGoValue(l *lua.State) (interface{}, error) {
	var result interface{}
	l.PushGoFunction(func(l *lua.State) int {
		result = e.luaToGo(l, 1, 0)
		return 0
	})
	l.Insert(-2) // converter, value
	if err := l.ProtectedCall(1, 0, 0); err != nil {
		l.Pop(1) // the error object
		return nil, err
	}
	return result, nil
}

// luaToGo converts a Lua stack value to a Go interface{}. The value stands in
// standsIn tables of the one that is converted.
//
// The value's TYPE is what decides, not what it could be converted to.
// `IsNumber` answers true for a string that parses as one — that is Lua's
// `lua_isnumber`, and it is the same coercion `tonumber` performs — so asking
// it first handed every numeric string back to the host as an integer. W3C
// SCXML B.2 makes that a datamodel defect rather than a formatting one:
// `1 + ”` is the string "1" in ECMAScript, and a host that receives 1 cannot
// tell it from arithmetic. Measured 2026-08-16 against
// `tests/ecmascript/ecma262_semantics.json`, which is also where it is pinned.
func (e *LuaEngine) luaToGo(l *lua.State, idx, standsIn int) interface{} {
	switch l.TypeOf(idx) {
	case lua.TypeBoolean:
		return l.ToBoolean(idx)
	case lua.TypeNumber:
		n, _ := l.ToNumber(idx)
		// ECMA-262 has one Number type; an integral value is handed over as
		// an integer so a host printing it does not render "3" as "3.0".
		if n == float64(int64(n)) {
			return int64(n)
		}
		return n
	case lua.TypeString:
		s, _ := l.ToString(idx)
		return s
	case lua.TypeTable:
		return e.luaTableToGo(l, idx, standsIn)
	default:
		// Nil, none, and the value kinds the datamodel cannot carry.
		return nil
	}
}

// luaTableToGo converts a Lua table to a Go map or slice.
//
// The table is read as a script reads it — `#t`, `t[i]` and `pairs(t)` — not
// raw. A system variable is bound as a read-only view whose own table is
// empty (§scxml-5.10, `_scxml_bind_system`), so a raw walk of `_event` or
// `_ioprocessors` answered an empty map.
func (e *LuaEngine) luaTableToGo(l *lua.State, idx, standsIn int) interface{} {
	if standsIn >= sce.JSONMaxDepth {
		lua.Errorf(l, "the value nests deeper than the %d levels a value leaves its script engine at, or holds itself",
			sce.JSONMaxDepth)
	}
	idx = l.AbsIndex(idx)
	// Six slots per level of nesting: the pairs walk holds the iterator, its
	// state and control, a key, a value and a copy of the key.
	lua.CheckStackWithMessage(l, 6, "converting a nested table")

	// Check if it's an array (has sequential integer keys)
	l.Length(idx)
	n, _ := l.ToNumber(-1)
	l.Pop(1)
	length := int(n)

	if length > 0 {
		// Treat as array
		result := make([]interface{}, length)
		for i := 1; i <= length; i++ {
			l.PushInteger(i)
			l.Table(idx)
			result[i-1] = e.luaToGo(l, -1, standsIn+1)
			l.Pop(1)
		}
		return result
	}

	// Treat as object
	result := make(map[string]interface{})
	forEachPair(l, idx, func() {
		// A copy of the key: `ToString` turns a number into a string where
		// it stands, and the walk needs the key it was given back.
		l.PushValue(-2)
		key, ok := l.ToString(-1)
		l.Pop(1)
		if ok {
			result[key] = e.luaToGo(l, -1, standsIn+1)
		}
	})
	return result
}

// forEachPair walks the table at idx as Lua 5.2's `pairs` does: through its
// `__pairs` metamethod when it has one, with `next` otherwise. visit is called
// with the key at -2 and the value at -1, and must leave the stack as it
// found it.
func forEachPair(l *lua.State, idx int, visit func()) {
	idx = l.AbsIndex(idx)
	if !lua.MetaField(l, idx, "__pairs") {
		l.PushNil()
		for l.Next(idx) {
			visit()
			l.Pop(1)
		}
		return
	}
	l.PushValue(idx)
	l.Call(1, 3) // iterator, state, control
	for {
		l.PushValue(-3)
		l.PushValue(-3)
		l.PushValue(-3)
		l.Call(2, 2) // iterator, state, control, key, value
		if l.IsNil(-2) {
			l.Pop(5)
			return
		}
		visit()
		l.Pop(1)      // iterator, state, control, key
		l.Replace(-2) // iterator, state, key: the key is the next control
	}
}

// pushGoValue pushes a Go value onto the Lua stack.
func (e *LuaEngine) pushGoValue(l *lua.State, value interface{}) {
	if value == nil {
		l.PushNil()
		return
	}
	switch v := value.(type) {
	case bool:
		l.PushBoolean(v)
	case int:
		l.PushNumber(float64(v))
	case int64:
		l.PushNumber(float64(v))
	case float64:
		l.PushNumber(v)
	case string:
		l.PushString(v)
	case []interface{}:
		nestedTable(l)
		for i, item := range v {
			e.pushGoValue(l, item)
			l.RawSetInt(-2, i+1)
		}
	case map[string]interface{}:
		nestedTable(l)
		for k, val := range v {
			l.PushString(k)
			e.pushGoValue(l, val)
			l.SetTable(-3)
		}
	default:
		l.PushString(fmt.Sprintf("%v", v))
	}
}

// isUndeclaredSimpleVariable checks if an expression is a simple variable reference
// to an undeclared variable. Port of Rust is_undeclared_simple_variable().
// W3C SCXML: JavaScript throws ReferenceError for undeclared variables; Lua returns nil.
func isUndeclaredSimpleVariable(expr string, sess *session) bool {
	if expr == "" {
		return false
	}
	// The ECMAScript frontend reads a datamodel variable whose name Lua cannot
	// spell — a Lua keyword such as `local` or `end` — through the globals
	// table, as `_ENV["name"]`. The name it addresses is the one to look up:
	// `_ENV` itself is an upvalue, never a declared variable, and taking it as
	// the base made every such read a ReferenceError. The cases are
	// tests/scripting/undeclared_reads.json.
	if rest, ok := strings.CutPrefix(expr, `_ENV["`); ok {
		if end := strings.Index(rest, `"]`); end >= 0 {
			return isUndeclaredName(rest[:end], sess)
		}
	}
	// Must start with letter or underscore
	first := expr[0]
	if !((first >= 'a' && first <= 'z') || (first >= 'A' && first <= 'Z') || first == '_') {
		return false
	}
	// Extract base identifier (before first '.' or '[')
	baseEnd := len(expr)
	for i := 0; i < len(expr); i++ {
		c := expr[i]
		if !((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_') {
			baseEnd = i
			break
		}
	}
	if baseEnd == 0 {
		return false
	}
	baseName := expr[:baseEnd]

	// Lua keywords are not variables
	switch baseName {
	case "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto",
		"if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while":
		return false
	}

	return isUndeclaredName(baseName, sess)
}

// isUndeclaredName reports whether name — a variable's name, however it is
// spelled — is neither declared nor a Lua standard library global (math,
// string, table, etc.).
func isUndeclaredName(name string, sess *session) bool {
	if sess.declaredVars[name] {
		return false
	}
	sess.l.Global(name)
	isNil := sess.l.IsNoneOrNil(-1)
	sess.l.Pop(1)
	return isNil
}

// registerNativeJSONParse overrides JSON.parse with a Go-native implementation.
// Required because go-lua lacks string.gsub which the Lua-based JSON.parse needs.
// Matches the behavior of the shared json_builtins.lua JSON.parse.
func (e *LuaEngine) registerNativeJSONParse(sess *session) {
	l := sess.l

	// Get the JSON table (created by json_builtins.lua)
	l.Global("JSON")
	if !l.IsTable(-1) {
		l.Pop(1)
		return
	}

	l.PushGoFunction(func(l *lua.State) int {
		s, ok := l.ToString(1)
		if !ok || s == "" {
			l.PushNil()
			return 1
		}

		jsonVal, ok := decodeJSON(s)
		if !ok {
			l.PushNil()
			return 1
		}

		pushJSONValue(l, jsonVal)
		return 1
	})
	l.SetField(-2, "parse")
	l.Pop(1) // pop JSON table
}

// decodeJSON parses a JSON document, reporting `false` when the text is not
// one. Both JSON entry points — the author-facing `JSON.parse` and the
// `_event.data` payload path — go through here so a document means the same
// thing whichever of the two reads it.
//
// The trailing-token check makes the accepted set a whole document rather than
// a prefix of one: `Decode` alone stops at the end of the first value, so
// `{"a":1} garbage` would otherwise parse.
//
// A text nested past what any runtime reads a JSON text to is no JSON to any of
// them (docs/adr/0087, "Amendment (2026-12-25)"), whatever encoding/json's own
// limit is.
func decodeJSON(s string) (interface{}, bool) {
	if sce.JSONNestsTooDeep(s) {
		return nil, false
	}
	dec := json.NewDecoder(strings.NewReader(s))
	var val interface{}
	if err := dec.Decode(&val); err != nil {
		return nil, false
	}
	if _, err := dec.Token(); err != io.EOF {
		return nil, false
	}
	return val, true
}

// nestedTable pushes the new table a nested value is held in, with the slots its
// members are set through asked for first: each container a value stands in keeps
// its table on the stack, and an object the name under way, while go-lua's stack
// starts at forty and grows only where it is asked to, so a push past its end is
// an index out of range.
func nestedTable(l *lua.State) {
	lua.CheckStackWithMessage(l, 3, "pushing a nested value")
	l.NewTable()
}

// pushJSONValue pushes a parsed JSON value onto the Lua stack.
func pushJSONValue(l *lua.State, val interface{}) {
	if val == nil {
		l.PushNil()
		return
	}
	switch v := val.(type) {
	case bool:
		l.PushBoolean(v)
	case float64:
		// Every JSON number lands here. This engine is go-lua, whose
		// `PushInteger` is `apiPush(float64(n))` — it has no integer subtype
		// to reach for, unlike the cpp and Rust engines' Lua 5.4. Splitting
		// integral values out would therefore be a distinction with no
		// observable difference; `tostring` already renders a whole float
		// without a fractional part.
		l.PushNumber(v)
	case string:
		l.PushString(v)
	case []interface{}:
		nestedTable(l)
		for i, item := range v {
			pushJSONValue(l, item)
			l.RawSetInt(-2, i+1) // Lua 1-based indexing
		}
	case map[string]interface{}:
		nestedTable(l)
		for k, item := range v {
			l.PushString(k)
			pushJSONValue(l, item)
			l.SetTable(-3)
		}
	default:
		l.PushString(fmt.Sprintf("%v", v))
	}
}
