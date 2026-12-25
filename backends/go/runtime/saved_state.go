// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package sce

import (
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"
)

// A `datamodel="sce-static"` machine's whole state, saved at a macrostep
// boundary and restored into a new process (SCE Accepted Subset §2.15, E17).
//
// What a saved state holds is everything a macrostep boundary holds that the
// document cannot recompute: where the machine is (its configuration and
// current leaf), every variable, what each `<history>` recorded, the delayed
// `<send>`s still waiting, the external queue in order, and, as a tree, every
// running child session with the same (docs/adr/0045).
//
// A delayed send is saved as the moment it comes due on the host's WALL clock,
// milliseconds since the Unix epoch, not as a wait: a wait would start again
// when the process came back, and a timer that ran out while it was dead would
// be late by exactly as long as it was dead.
//
// The format is one JSON document (`sce-saved-state`, version SavedFormat), the
// same on every backend, so what one backend saved another can read. A
// variable is keyed by its document id and written as its `sce:type` says: a
// number, except a 64-bit integer, written as a text so no reader that holds
// numbers as doubles loses its low bits; a byte string as its Latin-1 text; a
// record as an object of its fields; a list as an array.
//
// A saved state is bound to the SHAPE of the document it was saved from, a
// digest the generator computes of every state with its kind and parent and
// every variable with its type, not to the document's text.
//
// Cross-language siblings: `com.sce.runtime.SavedState` (Kotlin) and
// `sce_rust_runtime::saved_state` (Rust).

const (
	// SavedFormat1 is a state that names its running children by id alone.
	SavedFormat1 = 1
	// SavedFormat2 is a tree of sessions, each running child saved inside its
	// parent (docs/adr/0045), with an event's origin stored as a text and its
	// type beside it.
	SavedFormat2 = 2
	// SavedFormat3 is format 2 with an event's origin held as the one pair the
	// processor that delivered it wrote, and the sending session's id beside it
	// (docs/adr/0090, section 7). The tree is format 2's.
	SavedFormat3 = 3
	// SavedFormat4 is format 3 with each running host-run invocation's start
	// number, which start of its `<invoke>` in its session it is, and each
	// session's count of those starts (docs/adr/0107, D4): a restore starts a
	// running invocation again under the number it had. The tree and the events
	// are format 3's.
	SavedFormat4 = 4
	// SavedFormat5 is format 4 with the incarnation of the tree's root, written
	// once, at the root, right after its id (docs/adr/0150, D6): every session of
	// the tree holds it. The rest is format 4's.
	SavedFormat5 = 5
	// SavedFormat is the format this runtime writes for every state it saves
	// from a machine. It reads this one, SavedFormat4, SavedFormat3, SavedFormat2
	// and SavedFormat1.
	SavedFormat = SavedFormat5

	// SavedSchemaStatus is the stability status of the saved-state wire surface,
	// held in lockstep with `x-sce-schema-status` in
	// `schemas/sce-saved-state.v1.schema.json`,
	// `schemas/sce-saved-state.v2.schema.json`,
	// `schemas/sce-saved-state.v3.schema.json`,
	// `schemas/sce-saved-state.v4.schema.json` and
	// `schemas/sce-saved-state.v5.schema.json` (SCE_WIRE_CONTRACTS.md). A flip to
	// "stable" changes all six in one commit.
	SavedSchemaStatus = "pre-release"
)

// sessionAt is what a refusal inside a child session of a tree begins with,
// before the session's path.
const sessionAt = "the session at "

// StateRefusal is why a saved state cannot be restored, or a machine cannot be
// saved.
type StateRefusal struct {
	reason string
}

func (r *StateRefusal) Error() string { return r.reason }

// refuse is a refusal with the reason fmt.Sprintf makes of format and args.
func refuse(format string, args ...any) error {
	return &StateRefusal{reason: fmt.Sprintf(format, args...)}
}

// Refuse is a refusal with the given reason, for generated code to return.
func Refuse(reason string) error {
	return &StateRefusal{reason: reason}
}

// RefusalWithin is err, a refusal of the child session at path of the session
// that reads it (`invokes[0].session`): a tree is refused as a whole, and the
// reason names the session it is about by its path from the root (docs/adr/0045,
// section 2), `invokes[0].session.invokes[1].session` for a grandchild.
func RefusalWithin(err error, path string) error {
	reason := err.Error()
	if strings.HasPrefix(reason, sessionAt) {
		return &StateRefusal{reason: sessionAt + path + "." + strings.TrimPrefix(reason, sessionAt)}
	}
	return &StateRefusal{reason: sessionAt + path + ": " + reason}
}

// SavedHistory is what one `<history>` recorded when its parent was last exited
// (§scxml-3.10): state ids in document order, under the history's id.
type SavedHistory struct {
	ID     string
	States []string
}

// SavedInvokeStart is how many times the `<invoke>` ID has started in a session.
type SavedInvokeStart struct {
	ID    string
	Count int64
}

// SavedInvokes is the running child sessions of a saved session, as the format
// it was written in holds them.
type SavedInvokes struct {
	// Resumed is a tree of sessions, formats 2 and 3: each running child is saved
	// with its whole state and a restore resumes it where it stood. In format 1
	// the text holds the id of each `<invoke>` whose child is running and nothing
	// of the child, so a restore starts each again from its beginning.
	Resumed bool
	// IDs is format 1's running invocations, by the id the document gives them.
	IDs []string
	// Children is a tree's running children, in document order.
	Children []SavedChild
}

// InvokeIDs is the id the document gives each running `<invoke>`, in order.
func (i SavedInvokes) InvokeIDs() []string {
	if !i.Resumed {
		return i.IDs
	}
	ids := make([]string, len(i.Children))
	for at, child := range i.Children {
		ids[at] = child.ID
	}
	return ids
}

// SavedChild is a running child session, saved inside the session that started
// it (docs/adr/0045, section 1).
type SavedChild struct {
	// ID is the id the document gives the `<invoke>` that started it.
	ID string
	// Start is which start of that `<invoke>` this is in its parent, counted
	// from 1: the count the parent's InvokeStarts holds for it.
	Start int64
	// InvokeID is the id the child was started under, as `_event.invokeid` and an
	// `idlocation` variable hold it: carried, not computed again.
	InvokeID string
	// Document is the document the child runs: the child's name for a static
	// `<invoke>`, the candidate's for a hybrid one.
	Document string
	// Session is the child's own state, its running children included.
	Session *SavedState
}

// SavedRevision is the revision of one record schema or enum a state was saved
// at.
type SavedRevision struct {
	// Key is the event the record schema declares, or `enum:` and the enum's
	// document, which names it in `revisions`.
	Key string
	// Revision is the `sce:revision` where the state was saved, 2 or later.
	Revision int
	// Fields is the SHA-256, as lowercase hex, of what that revision declares.
	Fields string
}

// SavedEvent is one event of a saved external queue: its name and the `_event`
// fields a document can read (§scxml-5.10.1). A typed payload is not saved; it
// is lifted again from Data when the event is delivered, the one path every
// other delivery takes.
type SavedEvent struct {
	Name   string
	Data   string
	Type   string
	SendID string
	// Origin is `_event.origin` and `_event.origintype`, the pair the processor
	// that delivered the event wrote; nil for an event no processor stamped
	// (docs/adr/0090, section 1). A format-1 or format-2 text's `origin` and
	// `origintype` are read as it by ReadStoredOrigin.
	Origin *EventOrigin
	// Sender is the id of the session that sent the event, written by the
	// processor that delivered it from that session (EventMetadata.Sender), and
	// then Origin is never nil: it is the reply address that processor wrote,
	// which no rule ties to the sender. Empty for an event no session sent.
	Sender   string
	InvokeID string
	// HostInvokeToken is the token a host-run invocation's completion or failure
	// was stamped with when it was accepted, nil for any other event. A
	// completion that was accepted and is still queued has to keep the stamp
	// across a save, or the restored machine would refuse the one answer it was
	// waiting for.
	HostInvokeToken *int64
}

// SavedHostInvoke is an `<invoke>` a declared host invoker is running, as it is
// started again (§scxml-6.4.1): every field is what the request the host was
// handed carried.
type SavedHostInvoke struct {
	ProcessorType string
	InvokeID      string
	// Start is which start of that `<invoke>` in this session it is, counted
	// from 1: the count HostInvokeStarts holds for it. A restore starts the
	// invocation again under this number (HostInvokeRequest.Start;
	// docs/adr/0107, D4). One read from a state of format 1, 2 or 3, which holds
	// none, is start 1: no host keyed a start by its number before format 4.
	Start   int64
	Src     string
	Params  map[string][]string
	Data    string
	Content string
	// Due is when its deadline comes due, in milliseconds since the Unix epoch on
	// the wall clock of the host that saved it; nil for an invocation that has
	// none.
	Due *int64
}

// SavedActKind is what a waiting `<send>` does when it comes due.
type SavedActKind string

const (
	// SavedActParent is an event for the session that started this one
	// (`#_parent`).
	SavedActParent SavedActKind = "parent"
	// SavedActChild is an event for a running child of this session
	// (`#_<invokeid>`).
	SavedActChild SavedActKind = "child"
	// SavedActRaise is an event for this session's external queue.
	SavedActRaise SavedActKind = "raise"
	// SavedActInternal is an event for this session's internal queue.
	SavedActInternal SavedActKind = "internal"
	// SavedActHost is a `<send>` a host-served processor performs (§scxml-6.2.5).
	SavedActHost SavedActKind = "host"
)

// SavedAct is what a waiting `<send>` does when it comes due. A delayed send to
// any other session is none of the five kinds, and a document that makes one is
// generated without the save API (§2.15).
type SavedAct struct {
	Kind SavedActKind
	// Event is the event's name, as the receiver resolves it.
	Event string
	// Data is `_event.data`, as the wire carries it.
	Data string
	// SendID is the `<send>`'s id, which a `<cancel>` names.
	SendID string
	// Origin and Sender are the origin and the sender the event carries when it
	// is delivered (docs/adr/0090, section 7): for a SavedActRaise,
	// SavedActParent or SavedActChild, the SCXML pair of the session that sent
	// it and that session's id; none for a SavedActInternal, whose event is an
	// internal event, and for a SavedActHost, which delivers no event.
	Origin *EventOrigin
	Sender string
	// InvokeID names the child a SavedActChild is for, and is
	// `_event.invokeid` of the event a SavedActHost was sent while processing.
	InvokeID string
	// ProcessorType, Target, Content and Params are a SavedActHost's: every field
	// is what the document wrote.
	ProcessorType string
	Target        string
	Content       string
	Params        map[string][]string
}

// SavedSend is one delayed `<send>` that has not been delivered yet.
type SavedSend struct {
	// Due is when it comes due, in milliseconds since the Unix epoch on the wall
	// clock of the host that saved it.
	Due int64
	Act SavedAct
}

// SavedState is a machine's whole state at a macrostep boundary.
type SavedState struct {
	// Shape is the shape of the document the machine was generated from.
	Shape string
	// Configuration is the active configuration, as state ids.
	Configuration []string
	// Current is the current leaf, as a state id: which of a `<parallel>`'s
	// regions the machine last stood in, which the configuration alone cannot
	// say.
	Current string
	// Variables is every variable by document id, in declaration order, each value
	// as the JSON value model holds it.
	Variables *JSONObject
	// History is what each `<history>` recorded, ordered by the history's id. A
	// history that has recorded nothing is absent.
	History []SavedHistory
	// Pending is the delayed `<send>`s still waiting, in the order they would be
	// delivered.
	Pending []SavedSend
	// Invokes is the `<invoke>`s whose child session is running (§scxml-6.4).
	Invokes SavedInvokes
	// HostInvokes is the `<invoke>`s a declared host invoker is running
	// (§scxml-6.4.1), by `(type, id)`.
	HostInvokes []SavedHostInvoke
	// HostInvokeStarts is how many times each host-run `<invoke>` of the
	// document has started in this session, for each started at least once,
	// ordered by the id's bytes: a start after a restore is numbered on from it
	// (docs/adr/0107, D4). Read from a state of format 1, 2 or 3, which counted
	// none, as 1 for each invocation HostInvokes lists.
	HostInvokeStarts []SavedInvokeStart
	// HostInvokeToken is the token the next host-run start receives.
	HostInvokeToken int64
	// AutoSendSeq is how many ids the machine has generated for a
	// `<send idlocation>`.
	AutoSendSeq int64
	// External is the external queue, front first.
	External []SavedEvent
	// Revisions is the revision each record schema and enum past its first was
	// saved at, ordered by key. Empty when every one is in its first revision.
	Revisions []SavedRevision
	// Features is the configuration of a product line the machine was built for
	// (docs/adr/0057 §7): the features it turns on, sorted, each once. Nil for a
	// machine of no product line, which is every machine of a document that
	// imports no feature model; a non-nil empty slice is the configuration that
	// turns no feature on. A restore judges it before the shape
	// (CheckSavedFeatures).
	Features []string
	// SessionID is the session's own id (`_sessionid`). An XML Nmtoken in a tree
	// (formats 2 and 3); empty in a format-1 state, which holds none.
	SessionID string
	// InvokeStarts is how many times each `<invoke>` of the document has started
	// in this session, for each started at least once, in document order. Empty
	// in a format-1 state.
	InvokeStarts []SavedInvokeStart
	// Incarnation is the incarnation of the tree's root (docs/adr/0150, D6),
	// which a restore binds with the id and every session of the tree holds:
	// read from the root of a format-5 text into each of its sessions, and
	// written once, at the root. Nil for a tree read from a text before format 5,
	// which held none and is written back without one, and for a format-1 state.
	Incarnation *Incarnation
}

// Variable is the variable id, or a refusal naming it.
func (s *SavedState) Variable(id string) (any, error) {
	value, held := s.Variables.Get(id)
	if !held {
		return nil, refuse("the saved state has no variable '%s'", id)
	}
	return value, nil
}

// Format is the format this state is written in: SavedFormat for a tree of
// sessions, SavedFormat1 for a state that names its running children by id
// alone. A tree read from a format-2, format-3 or format-4 text is written back
// as format 5, since it holds the pairs its origins were read as
// (docs/adr/0090, section 7) and the start numbers its host-run invocations
// were read as (docs/adr/0107, D4), and without an incarnation, which it held
// none of (docs/adr/0150, D6); a format-1 state stays format 1, which has no
// place for a child's session.
func (s *SavedState) Format() int {
	if s.Invokes.Resumed {
		return SavedFormat
	}
	return SavedFormat1
}

// BoundSessionID is the id a restore binds the session to: the saved one, for a
// tree, since the session carries on and every child's id and a peer's address
// name it (docs/adr/0045); false for a format-1 state, which holds none, so the
// restored machine keeps the id it was created with.
func (s *SavedState) BoundSessionID() (string, bool) {
	if s.Format() != SavedFormat1 {
		return s.SessionID, true
	}
	return "", false
}

// InvokeStart is how many times the `<invoke>` id had started in this session
// when it was saved: 0 for one that had not, and for every one of a format-1
// state, which holds no count.
func (s *SavedState) InvokeStart(id string) int64 {
	return countOf(s.InvokeStarts, id)
}

// HostInvokeStart is how many times the host-run `<invoke>` id had started in
// this session when it was saved: 0 for one that had not.
func (s *SavedState) HostInvokeStart(id string) int64 {
	return countOf(s.HostInvokeStarts, id)
}

// countOf is the count starts holds for id, 0 for none.
func countOf(starts []SavedInvokeStart, id string) int64 {
	for _, started := range starts {
		if started.ID == id {
			return started.Count
		}
	}
	return 0
}

// savedChildLevels is the containers a child's session stands in below its
// parent's session: the parent's `invokes`, the child, and the session's own
// object counted there.
const savedChildLevels = 3

// savedOwnLevels is the most containers a session nests besides its variables and
// its children: the values of one parameter of a waiting `<send>`, an array in
// `params`, in the send, in `pending`, in the session.
const savedOwnLevels = 5

// levelsAtMost is the most containers the text of the state nests, one inside
// another: a variable stands in the session's object and `variables`, and a
// child's session in the `invokes` of its parent's, whose own other members nest
// at most savedOwnLevels.
func (s *SavedState) levelsAtMost() int {
	levels := savedOwnLevels
	if s.Variables != nil {
		for _, value := range s.Variables.members {
			levels = max(levels, 2+jsonDepth(value))
		}
	}
	for _, child := range s.Invokes.Children {
		levels = max(levels, savedChildLevels+child.Session.levelsAtMost())
	}
	return levels
}

// wouldBeRead is nil where a restore reads the text of the state, or why not: one
// that nests past JSONMaxDepth is refused by every reader of every backend. The
// text itself is read back only where it could.
//
// Cross-language sibling: `sce_rust_runtime::saved_state::save`.
func (s *SavedState) wouldBeRead() error {
	if s.levelsAtMost() <= JSONMaxDepth {
		return nil
	}
	if _, err := ParseJSON(s.ToJSON()); err != nil {
		return refuse("the saved state would be %s, so no restore would read it: each session running inside "+
			"another nests its state %d levels deeper", err.Error(), savedChildLevels)
	}
	return nil
}

// ToJSON is the state as `sce-saved-state` JSON, in the format it is of: the
// root of the text, with its `format`.
func (s *SavedState) ToJSON() string {
	members := NewJSONObject()
	members.Set("format", JSONNumber(strconv.Itoa(s.Format())))
	s.writeSessionMembers(members, true)
	return WriteJSON(members)
}

// childSessionMembers is the members of this session, a running child's, in the
// order every backend writes them: format 1's, and in a tree `sessionid` after
// `shape` and `invokestarts` after `invokes`, each running child's session
// written by the same rule. A child writes no incarnation: it holds its root's,
// which the text holds once.
func (s *SavedState) childSessionMembers() *JSONObject {
	members := NewJSONObject()
	s.writeSessionMembers(members, false)
	return members
}

// writeSessionMembers writes this session's members into members, root saying
// whether it is the root of the text, which alone writes the tree's incarnation,
// right after its id (docs/adr/0150, D6).
func (s *SavedState) writeSessionMembers(members *JSONObject, root bool) {
	// One format for the whole text (docs/adr/0090, section 7): a child is of the
	// tree its root is, and states no format of its own.
	format := s.Format()
	members.Set("shape", s.Shape)
	if s.Invokes.Resumed {
		members.Set("sessionid", s.SessionID)
		if root && s.Incarnation != nil {
			members.Set("incarnation", s.Incarnation.Text())
		}
	}
	members.Set("configuration", stringsToJSON(s.Configuration))
	members.Set("current", s.Current)
	members.Set("variables", s.Variables)
	history := NewJSONObject()
	for _, recorded := range s.History {
		history.Set(recorded.ID, stringsToJSON(recorded.States))
	}
	members.Set("history", history)
	pending := make([]any, len(s.Pending))
	for at, send := range s.Pending {
		pending[at] = send.toJSONValue(format)
	}
	members.Set("pending", pending)
	if s.Invokes.Resumed {
		children := make([]any, len(s.Invokes.Children))
		for at, child := range s.Invokes.Children {
			children[at] = child.toJSONValue()
		}
		members.Set("invokes", children)
		starts := NewJSONObject()
		for _, started := range s.InvokeStarts {
			starts.Set(started.ID, strconv.FormatInt(started.Count, 10))
		}
		members.Set("invokestarts", starts)
	} else {
		members.Set("invokes", stringsToJSON(s.Invokes.IDs))
	}
	hosts := make([]any, len(s.HostInvokes))
	for at, host := range s.HostInvokes {
		hosts[at] = host.toJSONValue(format)
	}
	members.Set("hostinvokes", hosts)
	// docs/adr/0107, D4: format 4's count of host-run starts, after the
	// invocations.
	if format >= SavedFormat4 {
		hostStarts := NewJSONObject()
		for _, started := range s.HostInvokeStarts {
			hostStarts.Set(started.ID, strconv.FormatInt(started.Count, 10))
		}
		members.Set("hostinvokestarts", hostStarts)
	}
	members.Set("hostinvoketoken", strconv.FormatInt(s.HostInvokeToken, 10))
	members.Set("sendseq", strconv.FormatInt(s.AutoSendSeq, 10))
	external := make([]any, len(s.External))
	for at, event := range s.External {
		external[at] = event.toJSONValue(format)
	}
	members.Set("external", external)
	// Absent, not empty, when no record schema is past its first revision: the
	// text of such a state is the text it was before revisions existed.
	if len(s.Revisions) > 0 {
		revisions := NewJSONObject()
		for _, saved := range s.Revisions {
			revisions.Set(saved.Key, saved.toJSONValue())
		}
		members.Set("revisions", revisions)
	}
	// Absent for a machine of no product line, so the text of every other
	// machine is the text it was before configurations were recorded.
	if s.Features != nil {
		members.Set("features", stringsToJSON(s.Features))
	}
}

func stringsToJSON(texts []string) []any {
	out := make([]any, len(texts))
	for at, text := range texts {
		out[at] = text
	}
	return out
}

func (c SavedChild) toJSONValue() *JSONObject {
	members := NewJSONObject()
	members.Set("id", c.ID)
	members.Set("start", strconv.FormatInt(c.Start, 10))
	members.Set("invokeid", c.InvokeID)
	members.Set("document", c.Document)
	members.Set("session", c.Session.childSessionMembers())
	return members
}

func (r SavedRevision) toJSONValue() *JSONObject {
	members := NewJSONObject()
	members.Set("revision", JSONNumber(strconv.Itoa(r.Revision)))
	members.Set("fields", r.Fields)
	return members
}

func (e SavedEvent) toJSONValue(format int) *JSONObject {
	members := NewJSONObject()
	members.Set("name", e.Name)
	members.Set("data", e.Data)
	members.Set("type", e.Type)
	members.Set("sendid", e.SendID)
	if format == SavedFormat1 {
		members.Set("origin", StoredOriginText(e.Origin, e.Sender))
		members.Set("origintype", e.Origin.Processor())
	} else {
		setSavedOrigin(members, e.Origin, e.Sender)
	}
	members.Set("invokeid", e.InvokeID)
	members.Set("hostinvoketoken", optionalCount(e.HostInvokeToken))
	return members
}

// setSavedOrigin writes origin and sender as format 3 holds them
// (docs/adr/0090, section 7, "Text form"): `origin`, the pair with `processor`
// first and `address` second, then `sender`, the session's id, each null where
// there is none. Both are always written.
func setSavedOrigin(members *JSONObject, origin *EventOrigin, sender string) {
	if origin == nil {
		members.Set("origin", nil)
	} else {
		pair := NewJSONObject()
		pair.Set("processor", origin.Processor())
		pair.Set("address", origin.Address())
		members.Set("origin", pair)
	}
	if sender == "" {
		members.Set("sender", nil)
	} else {
		members.Set("sender", sender)
	}
}

// toJSONValue is the invocation as a text of format writes it: format 4 writes
// its start after its id; format 1 holds none.
func (h SavedHostInvoke) toJSONValue(format int) *JSONObject {
	members := NewJSONObject()
	members.Set("type", h.ProcessorType)
	members.Set("id", h.InvokeID)
	if format >= SavedFormat4 {
		members.Set("start", strconv.FormatInt(h.Start, 10))
	}
	members.Set("src", h.Src)
	members.Set("params", paramsToJSON(h.Params))
	members.Set("data", h.Data)
	members.Set("content", h.Content)
	members.Set("due", optionalCount(h.Due))
	return members
}

// optionalCount is a count as the text a saved state writes it as, or null.
func optionalCount(count *int64) any {
	if count == nil {
		return nil
	}
	return strconv.FormatInt(*count, 10)
}

// paramsToJSON is params as a saved state writes them: by name, so the text one
// machine writes is every backend's.
func paramsToJSON(params map[string][]string) *JSONObject {
	names := make([]string, 0, len(params))
	for name := range params {
		names = append(names, name)
	}
	sort.Strings(names)
	out := NewJSONObject()
	for _, name := range names {
		out.Set(name, stringsToJSON(params[name]))
	}
	return out
}

func (s SavedSend) toJSONValue(format int) *JSONObject {
	members := NewJSONObject()
	members.Set("due", strconv.FormatInt(s.Due, 10))
	act := s.Act
	members.Set("act", string(act.Kind))
	switch act.Kind {
	case SavedActParent, SavedActRaise, SavedActInternal, SavedActChild:
		if act.Kind == SavedActChild {
			members.Set("invokeid", act.InvokeID)
		}
		members.Set("event", act.Event)
		members.Set("data", act.Data)
		members.Set("sendid", act.SendID)
		if format == SavedFormat1 {
			members.Set("origin", StoredOriginText(act.Origin, act.Sender))
		} else {
			setSavedOrigin(members, act.Origin, act.Sender)
		}
	case SavedActHost:
		members.Set("type", act.ProcessorType)
		members.Set("event", act.Event)
		members.Set("target", act.Target)
		members.Set("content", act.Content)
		members.Set("params", paramsToJSON(act.Params))
		members.Set("sendid", act.SendID)
		members.Set("data", act.Data)
		members.Set("invokeid", act.InvokeID)
	default:
		panic("a saved act of a kind no format names")
	}
	return members
}

// SavedStateFromJSON reads `sce-saved-state` JSON, of format 1, 2, 3, 4 or 5.
// The shape is not judged here; the machine that restores it knows its own.
//
// The format is judged before anything else. A format-3 origin is read as it is
// written; a format-1 or format-2 origin is read as the pair the table of
// docs/adr/0090, section 7 gives it, so every state this returns holds pairs,
// whichever format it was read from.
func SavedStateFromJSON(text string) (*SavedState, error) {
	value, err := ParseJSON(text)
	if err != nil {
		return nil, refuse("the saved state is %s", err.Error())
	}
	members, ok := value.(*JSONObject)
	if !ok {
		return nil, refuse("the saved state is not an object")
	}
	written, held := members.Get("format")
	if !held {
		return nil, refuse("the saved state has no 'format'")
	}
	var format int
	switch written {
	case JSONNumber("1"):
		format = SavedFormat1
	case JSONNumber("2"):
		format = SavedFormat2
	case JSONNumber("3"):
		format = SavedFormat3
	case JSONNumber("4"):
		format = SavedFormat4
	case JSONNumber("5"):
		format = SavedFormat5
	default:
		return nil, refuse("the saved state is format %s, and this runtime reads formats %d, %d, %d, %d and %d",
			WriteJSON(written), SavedFormat1, SavedFormat2, SavedFormat3, SavedFormat4, SavedFormat5)
	}
	state, err := savedSessionFromJSON(members, format)
	if err != nil {
		return nil, err
	}
	incarnation, err := savedIncarnationFromJSON(members, format)
	if err != nil {
		return nil, err
	}
	state.holdIncarnation(incarnation)
	return state, nil
}

// savedIncarnationFromJSON is the incarnation root, the root of a text of
// format, holds (docs/adr/0150, D6): its `incarnation`, 32 lowercase
// hexadecimal digits, in a text of format 5 or later, where a root saved
// before format 5 and written again holds none; nil in a text of an earlier
// format, which holds none, and refused there.
func savedIncarnationFromJSON(root *JSONObject, format int) (*Incarnation, error) {
	written, held := root.Get("incarnation")
	if !held {
		return nil, nil
	}
	if format < SavedFormat5 {
		return nil, refuse("the saved state is format %d and holds an 'incarnation', which a text of format "+
			"%d or later holds", format, SavedFormat5)
	}
	text, ok := written.(string)
	if !ok {
		return nil, refuse("'incarnation' is not a text")
	}
	incarnation, ok := IncarnationOfText(text)
	if !ok {
		return nil, refuse("'incarnation' (%s) is not 16 bytes written as 32 lowercase hexadecimal digits", text)
	}
	return &incarnation, nil
}

// holdIncarnation makes incarnation, the root's, this session's and that of
// every session of the tree below it.
func (s *SavedState) holdIncarnation(incarnation *Incarnation) {
	s.Incarnation = incarnation
	for at := range s.Invokes.Children {
		s.Invokes.Children[at].Session.holdIncarnation(incarnation)
	}
}

// savedSessionFromJSON is the session members hold, of a text of format: the
// root, or a child's `session`, which states no `format` of its own.
func savedSessionFromJSON(members *JSONObject, format int) (*SavedState, error) {
	field := func(name string) (any, error) {
		value, held := members.Get(name)
		if !held {
			return nil, refuse("the saved state has no '%s'", name)
		}
		return value, nil
	}
	text := func(value any, what string) (string, error) {
		written, ok := value.(string)
		if !ok {
			return "", refuse("'%s' is not a text", what)
		}
		return written, nil
	}
	fieldText := func(name string) (string, error) {
		value, err := field(name)
		if err != nil {
			return "", err
		}
		return text(value, name)
	}
	fieldArray := func(name string) ([]any, error) {
		value, err := field(name)
		if err != nil {
			return nil, err
		}
		items, ok := value.([]any)
		if !ok {
			return nil, refuse("'%s' is not an array", name)
		}
		return items, nil
	}

	state := &SavedState{}

	configured, err := fieldArray("configuration")
	if err != nil {
		return nil, err
	}
	for _, item := range configured {
		id, err := text(item, "configuration")
		if err != nil {
			return nil, err
		}
		state.Configuration = append(state.Configuration, id)
	}
	if state.Configuration == nil {
		state.Configuration = []string{}
	}

	variables, err := field("variables")
	if err != nil {
		return nil, err
	}
	variableMembers, ok := variables.(*JSONObject)
	if !ok {
		return nil, refuse("'variables' is not an object")
	}
	state.Variables = variableMembers

	recorded, err := field("history")
	if err != nil {
		return nil, err
	}
	historyMembers, ok := recorded.(*JSONObject)
	if !ok {
		return nil, refuse("'history' is not an object")
	}
	for _, id := range historyMembers.Keys() {
		value, _ := historyMembers.Get(id)
		listed, ok := value.([]any)
		if !ok {
			return nil, refuse("'history.%s' is not an array", id)
		}
		states := []string{}
		for _, item := range listed {
			name, err := text(item, "history."+id)
			if err != nil {
				return nil, err
			}
			states = append(states, name)
		}
		state.History = append(state.History, SavedHistory{ID: id, States: states})
	}

	pending, err := fieldArray("pending")
	if err != nil {
		return nil, err
	}
	for at, item := range pending {
		send, err := savedSendFromJSON(item, fmt.Sprintf("pending[%d]", at), format)
		if err != nil {
			return nil, err
		}
		state.Pending = append(state.Pending, send)
	}

	listed, err := fieldArray("invokes")
	if err != nil {
		return nil, err
	}
	if format == SavedFormat1 {
		state.Invokes = SavedInvokes{IDs: []string{}}
		for _, item := range listed {
			id, err := text(item, "invokes")
			if err != nil {
				return nil, err
			}
			state.Invokes.IDs = append(state.Invokes.IDs, id)
		}
	} else {
		state.Invokes = SavedInvokes{Resumed: true}
		for at, item := range listed {
			child, err := savedChildFromJSON(item, at, format)
			if err != nil {
				return nil, err
			}
			state.Invokes.Children = append(state.Invokes.Children, child)
		}
	}

	// A tree's own members: the session's id and its count of starts.
	if format != SavedFormat1 {
		sessionID, err := fieldText("sessionid")
		if err != nil {
			return nil, err
		}
		if SessionIDRefusalOf(sessionID) != "" {
			return nil, refuse("'sessionid' (%s) is not an XML Nmtoken, which a session id is", sessionID)
		}
		state.SessionID = sessionID
		// docs/adr/0090, section 7: a raise, parent or child act of a format-2 text
		// whose stored `origin` is empty is a send of the session that holds it,
		// and is read as that session's pair and id.
		// In format 3 such an act names its sender, and it is this session: a
		// session's waiting send is its own (docs/adr/0090, section 7).
		for at := range state.Pending {
			act := &state.Pending[at].Act
			if act.Kind == SavedActInternal || act.Kind == SavedActHost {
				continue
			}
			switch {
			case format == SavedFormat2 && act.Sender == "":
				act.Origin, act.Sender = ScxmlOrigin(sessionID), sessionID
			case format >= SavedFormat3 && act.Sender != sessionID:
				return nil, refuse("'pending[%d].sender' is '%s', and this session is '%s': a %s act is this "+
					"session's own send", at, act.Sender, sessionID, act.Kind)
			}
		}
		counted, err := field("invokestarts")
		if err != nil {
			return nil, err
		}
		countedMembers, ok := counted.(*JSONObject)
		if !ok {
			return nil, refuse("'invokestarts' is not an object")
		}
		for _, id := range countedMembers.Keys() {
			count, _ := countedMembers.Get(id)
			written, ok := count.(string)
			if !ok {
				return nil, refuse("'invokestarts.%s' is not a text", id)
			}
			n, err := readSavedCount(written, "invokestarts."+id)
			if err != nil {
				return nil, err
			}
			state.InvokeStarts = append(state.InvokeStarts, SavedInvokeStart{ID: id, Count: n})
		}
	}

	hosts, err := fieldArray("hostinvokes")
	if err != nil {
		return nil, err
	}
	for at, item := range hosts {
		host, err := savedHostInvokeFromJSON(item, fmt.Sprintf("hostinvokes[%d]", at), format)
		if err != nil {
			return nil, err
		}
		state.HostInvokes = append(state.HostInvokes, host)
	}
	// docs/adr/0107, D4: format 4's count of host-run starts. A state of an
	// earlier format counted none: each invocation it lists is its `<invoke>`'s
	// first start, as savedHostInvokeFromJSON read it.
	if format >= SavedFormat4 {
		counted, err := field("hostinvokestarts")
		if err != nil {
			return nil, err
		}
		countedMembers, ok := counted.(*JSONObject)
		if !ok {
			return nil, refuse("'hostinvokestarts' is not an object")
		}
		for _, id := range countedMembers.Keys() {
			count, _ := countedMembers.Get(id)
			written, ok := count.(string)
			if !ok {
				return nil, refuse("'hostinvokestarts.%s' is not a text", id)
			}
			n, err := readSavedCount(written, "hostinvokestarts."+id)
			if err != nil {
				return nil, err
			}
			state.HostInvokeStarts = append(state.HostInvokeStarts, SavedInvokeStart{ID: id, Count: n})
		}
	} else {
		for _, host := range state.HostInvokes {
			if countOf(state.HostInvokeStarts, host.InvokeID) == 0 {
				state.HostInvokeStarts = append(state.HostInvokeStarts, SavedInvokeStart{ID: host.InvokeID, Count: host.Start})
			}
		}
		sort.Slice(state.HostInvokeStarts, func(i, j int) bool {
			return state.HostInvokeStarts[i].ID < state.HostInvokeStarts[j].ID
		})
	}

	for _, counter := range []struct {
		name string
		into *int64
	}{{"hostinvoketoken", &state.HostInvokeToken}, {"sendseq", &state.AutoSendSeq}} {
		written, err := field(counter.name)
		if err != nil {
			return nil, err
		}
		digits, ok := written.(string)
		if !ok {
			return nil, refuse("'%s' is not a text", counter.name)
		}
		n, err := readSavedToken(digits, counter.name)
		if err != nil {
			return nil, err
		}
		*counter.into = n
	}

	external, err := fieldArray("external")
	if err != nil {
		return nil, err
	}
	for at, item := range external {
		event, err := savedEventFromJSON(item, fmt.Sprintf("external[%d]", at), format)
		if err != nil {
			return nil, err
		}
		state.External = append(state.External, event)
	}

	// Optional, unlike every member above: a state whose record schemas are all
	// in their first revision leaves it out, as every state saved before schemas
	// had revisions does.
	if members.Has("revisions") {
		value, _ := members.Get("revisions")
		named, ok := value.(*JSONObject)
		if !ok {
			return nil, refuse("'revisions' is not an object")
		}
		if named.Len() == 0 {
			return nil, refuse("'revisions' names no schema; a state whose record schemas are all in their first " +
				"revision leaves it out")
		}
		for _, key := range named.Keys() {
			value, _ := named.Get(key)
			revision, err := savedRevisionFromJSON(key, value, "revisions."+key)
			if err != nil {
				return nil, err
			}
			state.Revisions = append(state.Revisions, revision)
		}
	}

	// Optional too: only a machine of a product line records the features it was
	// built with, as a set, so each is named once and in order.
	if members.Has("features") {
		value, _ := members.Get("features")
		items, ok := value.([]any)
		if !ok {
			return nil, refuse("'features' is not an array")
		}
		features := make([]string, 0, len(items))
		for _, item := range items {
			name, err := text(item, "features")
			if err != nil {
				return nil, err
			}
			features = append(features, name)
		}
		for at := 1; at < len(features); at++ {
			if features[at-1] >= features[at] {
				return nil, refuse("'features' is not in order or names a feature twice; it is a set, sorted")
			}
		}
		state.Features = features
	}

	if state.Shape, err = fieldText("shape"); err != nil {
		return nil, err
	}
	if state.Current, err = fieldText("current"); err != nil {
		return nil, err
	}
	return state, nil
}

// savedMemberText is the text member key of members, which what names in a
// refusal.
func savedMemberText(members *JSONObject, what, key string) (string, error) {
	value, held := members.Get(key)
	if !held {
		return "", refuse("'%s' has no '%s'", what, key)
	}
	text, ok := value.(string)
	if !ok {
		return "", refuse("'%s.%s' is not a text", what, key)
	}
	return text, nil
}

// savedMemberObject is value as an object, which what names in a refusal.
func savedMemberObject(value any, what string) (*JSONObject, error) {
	members, ok := value.(*JSONObject)
	if !ok {
		return nil, refuse("'%s' is not an object", what)
	}
	return members, nil
}

// savedChildFromJSON is the index-th running child of a session of a text of
// format, a tree: its session is read in the format of the text.
func savedChildFromJSON(value any, index, format int) (SavedChild, error) {
	what := fmt.Sprintf("invokes[%d]", index)
	members, err := savedMemberObject(value, what)
	if err != nil {
		return SavedChild{}, err
	}
	nonEmpty := func(key string) (string, error) {
		written, err := savedMemberText(members, what, key)
		if err != nil {
			return "", err
		}
		if written == "" {
			return "", refuse("'%s.%s' is empty", what, key)
		}
		return written, nil
	}
	startText, err := nonEmpty("start")
	if err != nil {
		return SavedChild{}, err
	}
	start, err := readSavedCount(startText, what+".start")
	if err != nil {
		return SavedChild{}, err
	}
	sessionValue, held := members.Get("session")
	if !held {
		return SavedChild{}, refuse("'%s' has no 'session'", what)
	}
	sessionMembers, ok := sessionValue.(*JSONObject)
	if !ok {
		return SavedChild{}, refuse("'%s.session' is not an object", what)
	}
	if sessionMembers.Has("format") {
		return SavedChild{}, refuse("'%s.session' states a format, which only the root of a tree does", what)
	}
	// docs/adr/0150, D6: a child holds its root's incarnation, which the text
	// holds once, at the root.
	if sessionMembers.Has("incarnation") {
		return SavedChild{}, refuse("'%s.session' holds an incarnation, which only the root of a tree does", what)
	}
	session, err := savedSessionFromJSON(sessionMembers, format)
	if err != nil {
		return SavedChild{}, RefusalWithin(err, what+".session")
	}
	id, err := nonEmpty("id")
	if err != nil {
		return SavedChild{}, err
	}
	invokeID, err := nonEmpty("invokeid")
	if err != nil {
		return SavedChild{}, err
	}
	document, err := nonEmpty("document")
	if err != nil {
		return SavedChild{}, err
	}
	return SavedChild{ID: id, Start: start, InvokeID: invokeID, Document: document, Session: session}, nil
}

// readSavedCount is a count of starts, as the text a saved state writes it as: a
// whole number from 1 with no leading zero, within a signed 64-bit count, as
// every backend reads one.
func readSavedCount(written, what string) (int64, error) {
	n, ok := parseSavedDigits(written)
	if !ok || n < 1 || strings.HasPrefix(written, "0") {
		return 0, refuse("'%s' (%s) is not a count of starts, a whole number from 1", what, written)
	}
	return n, nil
}

// readSavedToken is a host-run invocation's token, as the text a saved state
// writes it as: digits, within a signed 64-bit count, as every backend reads
// one.
func readSavedToken(written, what string) (int64, error) {
	n, ok := parseSavedDigits(written)
	if !ok {
		return 0, refuse("'%s' (%s) is not a whole number a token can be", what, written)
	}
	return n, nil
}

// readSavedMoment is a moment, as the text a saved state writes it as,
// milliseconds since the Unix epoch, which what (the member, named in a
// refusal) holds: a text of digits, as every 64-bit integer is, and one the
// other backends hold too.
func readSavedMoment(written, what string) (int64, error) {
	n, ok := parseSavedDigits(written)
	if !ok {
		return 0, refuse("'%s' (%s) is not a whole number of milliseconds", what, written)
	}
	return n, nil
}

// parseSavedDigits is written as a signed 64-bit whole number, when it is
// nothing but ASCII digits.
func parseSavedDigits(written string) (int64, bool) {
	if written == "" {
		return 0, false
	}
	for at := 0; at < len(written); at++ {
		if written[at] < '0' || written[at] > '9' {
			return 0, false
		}
	}
	n, err := strconv.ParseInt(written, 10, 64)
	if err != nil {
		return 0, false
	}
	return n, true
}

func savedRevisionFromJSON(key string, value any, what string) (SavedRevision, error) {
	members, err := savedMemberObject(value, what)
	if err != nil {
		return SavedRevision{}, err
	}
	if !members.Has("revision") {
		return SavedRevision{}, refuse("'%s' has no 'revision'", what)
	}
	if !members.Has("fields") {
		return SavedRevision{}, refuse("'%s' has no 'fields'", what)
	}
	revisionValue, _ := members.Get("revision")
	number, ok := revisionValue.(JSONNumber)
	if !ok {
		return SavedRevision{}, refuse("'%s.revision' is not a number", what)
	}
	written := string(number)
	revision, err := strconv.Atoi(written)
	if err != nil || revision < 2 || !isDigits(written) {
		return SavedRevision{}, refuse("'%s.revision' (%s) is not a revision past the first; a schema in its first "+
			"revision is left out", what, written)
	}
	fieldsValue, _ := members.Get("fields")
	fields, ok := fieldsValue.(string)
	if !ok || !isLowerHexDigest(fields) {
		return SavedRevision{}, refuse("'%s.fields' is not a SHA-256 written as lowercase hex", what)
	}
	return SavedRevision{Key: key, Revision: revision, Fields: fields}, nil
}

func isDigits(text string) bool {
	for at := 0; at < len(text); at++ {
		if text[at] < '0' || text[at] > '9' {
			return false
		}
	}
	return text != ""
}

func isLowerHexDigest(text string) bool {
	if len(text) != 64 {
		return false
	}
	for at := 0; at < len(text); at++ {
		c := text[at]
		if (c < '0' || c > '9') && (c < 'a' || c > 'f') {
			return false
		}
	}
	return true
}

// savedEventFromJSON is the queued event value, of a text of format, which what
// names in a refusal.
func savedEventFromJSON(value any, what string, format int) (SavedEvent, error) {
	members, err := savedMemberObject(value, what)
	if err != nil {
		return SavedEvent{}, err
	}
	var event SavedEvent
	// The token is judged first, as every backend judges it.
	if event.HostInvokeToken, err = savedOptionalMember(members, what, "hostinvoketoken", readSavedToken); err != nil {
		return SavedEvent{}, err
	}
	for _, member := range []struct {
		key  string
		into *string
	}{
		{"name", &event.Name}, {"data", &event.Data}, {"type", &event.Type}, {"sendid", &event.SendID},
	} {
		if *member.into, err = savedMemberText(members, what, member.key); err != nil {
			return SavedEvent{}, err
		}
	}
	if format >= SavedFormat3 {
		if event.Origin, event.Sender, err = savedOriginFromJSON(members, what); err != nil {
			return SavedEvent{}, err
		}
	} else {
		// docs/adr/0090, section 7: the pair a format-1 or format-2 origin is read
		// as, by the one reader every backend holds.
		origin, err := savedMemberText(members, what, "origin")
		if err != nil {
			return SavedEvent{}, err
		}
		originType, err := savedMemberText(members, what, "origintype")
		if err != nil {
			return SavedEvent{}, err
		}
		event.Origin, event.Sender = ReadStoredOrigin(origin, originType)
	}
	if event.InvokeID, err = savedMemberText(members, what, "invokeid"); err != nil {
		return SavedEvent{}, err
	}
	return event, nil
}

// savedOriginFromJSON is the `origin` and the `sender` of the format-3 record
// members, which what names in a refusal, read as they are written: neither is
// derived from the other (docs/adr/0090, section 7). The record is refused for
// an `origin` that is neither null nor a pair, for a `sender` that is not a
// session id, and for a sender beside a null origin: a session that sent an
// event always has a reply address.
//
// The address beside a sender is the reply address the processor that delivered
// the event wrote, and no rule ties it to the sender: the SCXML processor writes
// the sender's local location, and the Mesh transport, for a remote child or
// parent session, that session's endpoint. Only a session's own waiting send is
// held to its SCXML pair (savedSendOriginFromJSON).
func savedOriginFromJSON(members *JSONObject, what string) (*EventOrigin, string, error) {
	written, held := members.Get("origin")
	if !held {
		return nil, "", refuse("'%s' has no 'origin'", what)
	}
	var origin *EventOrigin
	switch value := written.(type) {
	case nil:
	case *JSONObject:
		pair, err := savedOriginPairFromJSON(value, what+".origin")
		if err != nil {
			return nil, "", err
		}
		origin = pair
	default:
		return nil, "", refuse("'%s.origin' is neither null nor a pair of 'processor' and 'address'", what)
	}
	written, held = members.Get("sender")
	if !held {
		return nil, "", refuse("'%s' has no 'sender'", what)
	}
	sender := ""
	switch value := written.(type) {
	case nil:
	case string:
		if SessionIDRefusalOf(value) != "" {
			return nil, "", refuse("'%s.sender' (%s) is not an XML Nmtoken, which a session id is", what, value)
		}
		sender = value
	default:
		return nil, "", refuse("'%s.sender' is neither a text nor null", what)
	}
	if sender != "" && origin == nil {
		return nil, "", refuse("'%s.origin' is null beside the sender '%s', and a session that sends an event "+
			"always has a reply address", what, sender)
	}
	return origin, sender, nil
}

// savedOriginPairFromJSON is pair, a format-3 origin, which what names in a
// refusal: `processor` and `address`, each a text that is not empty, and no
// other member. Never half a pair.
func savedOriginPairFromJSON(pair *JSONObject, what string) (*EventOrigin, error) {
	for _, key := range pair.Keys() {
		if key != "processor" && key != "address" {
			return nil, refuse("'%s' holds '%s', and a pair holds 'processor' and 'address' alone", what, key)
		}
	}
	member := func(key string) (string, error) {
		text, err := savedMemberText(pair, what, key)
		if err != nil {
			return "", err
		}
		if text == "" {
			return "", refuse("'%s.%s' is empty, and a pair is whole or null", what, key)
		}
		return text, nil
	}
	processor, err := member("processor")
	if err != nil {
		return nil, err
	}
	address, err := member("address")
	if err != nil {
		return nil, err
	}
	return NewEventOrigin(processor, address), nil
}

// savedOptionalMember is the member key of members, which is null or a text read
// by read.
func savedOptionalMember(
	members *JSONObject, what, key string, read func(string, string) (int64, error),
) (*int64, error) {
	value, held := members.Get(key)
	if !held {
		return nil, refuse("'%s' has no '%s'", what, key)
	}
	switch written := value.(type) {
	case nil:
		return nil, nil
	case string:
		n, err := read(written, what+"."+key)
		if err != nil {
			return nil, err
		}
		return &n, nil
	default:
		return nil, refuse("'%s.%s' is neither a text nor null", what, key)
	}
}

// savedParamsFromJSON is the member `params` of members, read as an object of
// arrays of texts, by name; what names members in a refusal.
func savedParamsFromJSON(members *JSONObject, what string) (map[string][]string, error) {
	value, held := members.Get("params")
	if !held {
		return nil, refuse("'%s' has no 'params'", what)
	}
	params, ok := value.(*JSONObject)
	if !ok {
		return nil, refuse("'%s.params' is not an object", what)
	}
	read := map[string][]string{}
	for _, name := range params.Keys() {
		values, _ := params.Get(name)
		list, ok := values.([]any)
		if !ok {
			return nil, refuse("'%s.params.%s' is not an array", what, name)
		}
		texts := make([]string, 0, len(list))
		for _, item := range list {
			text, ok := item.(string)
			if !ok {
				return nil, refuse("'%s.params.%s' holds a value that is not a text", what, name)
			}
			texts = append(texts, text)
		}
		read[name] = texts
	}
	return read, nil
}

func savedHostInvokeFromJSON(value any, what string, format int) (SavedHostInvoke, error) {
	members, err := savedMemberObject(value, what)
	if err != nil {
		return SavedHostInvoke{}, err
	}
	// docs/adr/0107, D4: one of format 1, 2 or 3 is its `<invoke>`'s first start.
	host := SavedHostInvoke{Start: 1}
	if format >= SavedFormat4 {
		startText, err := savedMemberText(members, what, "start")
		if err != nil {
			return SavedHostInvoke{}, err
		}
		if host.Start, err = readSavedCount(startText, what+".start"); err != nil {
			return SavedHostInvoke{}, err
		}
	}
	text := func(key string, into *string) error {
		written, err := savedMemberText(members, what, key)
		if err != nil {
			return err
		}
		*into = written
		return nil
	}
	if host.Due, err = savedOptionalMember(members, what, "due", readSavedMoment); err != nil {
		return SavedHostInvoke{}, err
	}
	if err = text("type", &host.ProcessorType); err != nil {
		return SavedHostInvoke{}, err
	}
	if err = text("id", &host.InvokeID); err != nil {
		return SavedHostInvoke{}, err
	}
	if err = text("src", &host.Src); err != nil {
		return SavedHostInvoke{}, err
	}
	if host.Params, err = savedParamsFromJSON(members, what); err != nil {
		return SavedHostInvoke{}, err
	}
	if err = text("data", &host.Data); err != nil {
		return SavedHostInvoke{}, err
	}
	if err = text("content", &host.Content); err != nil {
		return SavedHostInvoke{}, err
	}
	return host, nil
}

// savedSendFromJSON is the waiting send value, of a state of format; a send to
// the parent or to a child is an act of a tree only.
func savedSendFromJSON(value any, what string, format int) (SavedSend, error) {
	members, err := savedMemberObject(value, what)
	if err != nil {
		return SavedSend{}, err
	}
	text := func(key string) (string, error) { return savedMemberText(members, what, key) }
	dueText, err := text("due")
	if err != nil {
		return SavedSend{}, err
	}
	due, err := readSavedMoment(dueText, what+".due")
	if err != nil {
		return SavedSend{}, err
	}
	name, err := text("act")
	if err != nil {
		return SavedSend{}, err
	}
	act := SavedAct{Kind: SavedActKind(name)}
	// The members each act reads, in the order every backend reads them.
	var into []*string
	var keys []string
	switch act.Kind {
	case SavedActParent, SavedActChild:
		if format == SavedFormat1 {
			return SavedSend{}, refuse("'%s.act' is '%s', which is not raise, internal or host, the acts of format 1",
				what, name)
		}
		if act.Kind == SavedActChild {
			keys, into = []string{"invokeid"}, []*string{&act.InvokeID}
		}
		keys = append(keys, "event", "data", "sendid")
		into = append(into, &act.Event, &act.Data, &act.SendID)
	case SavedActRaise, SavedActInternal:
		keys = []string{"event", "data", "sendid"}
		into = []*string{&act.Event, &act.Data, &act.SendID}
	case SavedActHost:
		keys = []string{"type", "event", "target", "content"}
		into = []*string{&act.ProcessorType, &act.Event, &act.Target, &act.Content}
	default:
		if format == SavedFormat1 {
			return SavedSend{}, refuse("'%s.act' is '%s', which is not raise, internal or host, the acts of format 1",
				what, name)
		}
		return SavedSend{}, refuse("'%s.act' is '%s', which is not raise, internal, host, parent or child", what, name)
	}
	for at, key := range keys {
		if *into[at], err = text(key); err != nil {
			return SavedSend{}, err
		}
	}
	if act.Kind != SavedActHost {
		// An act that delivers an event to a session carries its origin and its
		// sender; a host act delivers none and carries neither.
		if act.Origin, act.Sender, err = savedSendOriginFromJSON(members, what, act.Kind, format); err != nil {
			return SavedSend{}, err
		}
	} else {
		if act.Params, err = savedParamsFromJSON(members, what); err != nil {
			return SavedSend{}, err
		}
		if act.SendID, err = text("sendid"); err != nil {
			return SavedSend{}, err
		}
		if act.Data, err = text("data"); err != nil {
			return SavedSend{}, err
		}
		if act.InvokeID, err = text("invokeid"); err != nil {
			return SavedSend{}, err
		}
	}
	return SavedSend{Due: due, Act: act}, nil
}

// savedSendOriginFromJSON is the origin and the sender of the waiting send
// members, of a text of format, whose act is kind and which what names in a
// refusal (docs/adr/0090, section 7).
//
// A `raise`, `parent` or `child` act is this session's own send, which the
// SCXML processor delivers: in format 3 it names its sender, beside that
// session's pair, and in formats 1 and 2 its stored `origin` is the sender's id,
// or its location, read as that session's pair; a text that gives no XML
// Nmtoken as the sender names no session and is refused. One a format-2 text
// stored with an empty `origin` is read as the send of the session that holds
// it, once that session's id is read (savedSessionFromJSON); a format-1 text
// holds no id, and
// the machine that restores it arms such a send as its own. An `internal` act
// delivers an internal event, which has no origin: in format 3 it holds neither
// member, and in formats 1 and 2 its stored `origin` is not read.
func savedSendOriginFromJSON(
	members *JSONObject, what string, kind SavedActKind, format int,
) (*EventOrigin, string, error) {
	if format < SavedFormat3 {
		stored, err := savedMemberText(members, what, "origin")
		if err != nil {
			return nil, "", err
		}
		if kind == SavedActInternal {
			return nil, "", nil
		}
		if stored == "" {
			return nil, "", nil
		}
		// A stored origin names the act's session by its id or by its SCXML
		// location, and the sender read from it is that id, an XML Nmtoken.
		// Any other text, the location's prefix alone among them, names no
		// session; a queued event that stored such a text is read as the pair
		// as saved instead.
		sender := ReadStoredSender(stored)
		if !IsNmtoken(sender) {
			return nil, "", refuse("'%s.origin' is '%s', which names no session: a %s act is a session's own "+
				"send, and its stored origin is that session's id or its SCXML location", what, stored, kind)
		}
		return ScxmlOrigin(sender), sender, nil
	}
	origin, sender, err := savedOriginFromJSON(members, what)
	if err != nil {
		return nil, "", err
	}
	if kind == SavedActInternal {
		if origin != nil || sender != "" {
			return nil, "", refuse("'%s' is an internal act, whose event is an internal event and has no origin, "+
				"and it holds an origin or a sender", what)
		}
		return nil, "", nil
	}
	if sender == "" {
		return nil, "", refuse("'%s' is a %s act, a send of this session, and names no sender", what, kind)
	}
	if !origin.Equal(ScxmlOrigin(sender)) {
		return nil, "", refuse("'%s.origin' is not the SCXML pair of its sender '%s', which is the origin the "+
			"SCXML processor writes for a send of this session", what, sender)
	}
	return origin, sender, nil
}

// SavedWallClockMs is the wall clock now, in milliseconds since the Unix epoch:
// what a host that has no clock of its own to give Save and Restore gives them.
func SavedWallClockMs() int64 {
	return time.Now().UnixMilli()
}

// SavedShape is what a machine's saved state is bound to: the document's shape,
// and the revisions of each schema a record variable of it is of (docs/adr/0044).
// The generator computes it, and every saved state is written and judged against
// it.
type SavedShape struct {
	// First is the shape a state names when every record schema it holds is in
	// its first revision.
	First string
	// Revised is the shape a state names when it names a later revision of any
	// record schema. A reader that predates revisions knows only the first shape,
	// so it refuses such a state rather than read it without the fields it does
	// not know.
	Revised string
	// Format2First is First as a tree names it, in format 2 and in format 3,
	// which changes no shape (docs/adr/0045, section 2; docs/adr/0090, section
	// 7): each enum-typed variable and record field spelled by its enum's
	// document rather than by the alias it is imported under.
	Format2First string
	// Format2Revised is Revised as a tree names it.
	Format2Revised string
	// Records is each record schema a variable is of, by the event it declares,
	// ordered by it.
	Records []RecordLineage
	// Enums is each enum a value of the state is of, by its key, ordered by it.
	Enums []EnumLineage
	// Features is the configuration of a product line the machine was built for,
	// sorted (SavedState.Features); nil for a machine of no product line, and a
	// non-nil empty slice for the configuration that turns no feature on.
	Features []string
}

// EnumLineage is an enum a value of a machine's state is of, as a saved state
// names it (docs/adr/0044).
type EnumLineage struct {
	// Key is `enum:` and the enum's document, which names it in `revisions`.
	Key string
	// Revision is the enum's revision in this machine.
	Revision int
	// Revisions is the digest of what each revision from the second to Revision
	// declares, in order.
	Revisions []string
	// Added is each variant a revision past the first added.
	Added []AddedVariant
	// Holders is where a value of it is held.
	Holders []EnumHolder
}

// AddedVariant is a variant a revision past the first added to an enum.
type AddedVariant struct {
	Name  string
	Since int
}

// EnumHolder is where a value of an EnumLineage is held.
type EnumHolder struct {
	// Variable is the variable's document id.
	Variable string
	// Field is the field of the record the variable holds, for a value held in a
	// record; nil for a variable of the enum.
	Field *string
	// List is whether the variable holds a list of such records rather than one.
	List bool
}

// FieldNamed is name as the optional field an EnumHolder names, for a holder of
// an enum held in a record.
func FieldNamed(name string) *string { return &name }

// RecordLineage is a record schema a machine's variables are of, as a saved
// state names it.
type RecordLineage struct {
	// Event is the event the schema declares, which names it in `revisions`.
	Event string
	// Revision is the schema's revision in this machine.
	Revision int
	// Revisions is the digest of what each revision from the second to Revision
	// declares, in order.
	Revisions []string
	// Added is each field a revision past the first added, in the schema's order.
	Added []AddedField
	// Widened is each field a revision widened from T to optional<T>, in the
	// schema's order (docs/adr/0055, section 6).
	Widened []WidenedField
	// Holders is the variables that hold a record of it, or a list of them.
	Holders []RecordHolder
}

// WidenedField is a field a revision widened from T to optional<T>
// (`sce:optional-since`). A record saved before that revision holds it as a value
// of T, so a null there is no absence: UpgradeSavedState refuses it.
type WidenedField struct {
	// ID is the field's id, the member a saved record holds it under.
	ID string
	// Since is the revision that added the field (1 for a field of the first
	// revision): a record saved before it holds no member for it.
	Since int
	// OptionalSince is the revision that widened it.
	OptionalSince int
}

// AddedField is a field a revision past the first added to a record schema.
type AddedField struct {
	// ID is the field's id, the member a saved record holds it under.
	ID    string
	Since int
	// Default is its `sce:default` as saved-state JSON.
	Default string
}

// RecordHolder is a variable that holds a record of a RecordLineage.
type RecordHolder struct {
	Variable string
	List     bool
}

// CheckSavedFeatures refuses saved unless it was taken in the configuration
// features of a product line, or both are of none (docs/adr/0057 §7). Judged
// before the shape, which differs too between builds that differ in states or
// variables, so a state of another build is refused by the features that differ
// and not by a digest. A build with fewer features lacks states or data the
// state may hold, and one with more has data and invocations the saved run never
// initialised or started: either is refused. Carrying a state across
// configurations is a migration, which a restore does not do.
//
// Nil is no configuration and a non-nil empty slice the configuration that turns
// no feature on, in saved.Features and in features alike.
func CheckSavedFeatures(saved *SavedState, features []string) error {
	list := func(names []string) string { return "[" + strings.Join(names, ", ") + "]" }
	switch {
	case saved.Features == nil && features == nil:
		return nil
	case saved.Features != nil && features != nil:
		if slices.Equal(saved.Features, features) {
			return nil
		}
		var onlySaved, onlyBuilt []string
		for _, feature := range saved.Features {
			if !slices.Contains(features, feature) {
				onlySaved = append(onlySaved, feature)
			}
		}
		for _, feature := range features {
			if !slices.Contains(saved.Features, feature) {
				onlyBuilt = append(onlyBuilt, feature)
			}
		}
		var differ []string
		if len(onlySaved) > 0 {
			differ = append(differ, list(onlySaved)+" on only where it was saved")
		}
		if len(onlyBuilt) > 0 {
			differ = append(differ, list(onlyBuilt)+" on only in this build")
		}
		return refuse("the saved state was taken with the features %s on, and this machine is built with %s: %s",
			list(saved.Features), list(features), strings.Join(differ, ", "))
	case saved.Features == nil:
		return refuse("the saved state records no features, and this machine is built with the features %s on",
			list(features))
	default:
		return refuse("the saved state was taken with the features %s on, and this machine is built from a "+
			"document of no feature model", list(saved.Features))
	}
}

// CheckSavedShape refuses saved unless it was saved from a document of this
// shape, judged before any variable is read, so a state saved from another
// document is refused for that and not for whichever variable it happens to
// lack.
func CheckSavedShape(saved *SavedState, shape string) error {
	if saved.Shape != shape {
		return refuse("the saved state is of a document of shape %s, and this machine's is %s", saved.Shape, shape)
	}
	return nil
}

// UpgradeSavedState is saved as a state of the machine whose saved state is
// bound to shape, or the refusal that says why it is not one (docs/adr/0044),
// judged before any variable is read, as CheckSavedShape is.
//
// A state that names no revision is of the first shape; one that does is of the
// revised shape, and each revision it names is of a schema a record variable of
// this machine is of, no later than this machine's revision of it, and declares
// what this machine's revision of that number declares. Such a state is then read
// as one of this machine: each record of a schema saved at an earlier revision
// takes the default of every field a later revision added. A record that already
// holds such a field is refused, since the revision it was saved at does not
// declare it, and so is one that holds null in a field a later revision widened
// to optional, since at the revision it was saved at the field was a value of its
// present type and no build wrote it absent (docs/adr/0055, section 6).
//
// The configuration the state was taken in is judged first, before the shape
// (CheckSavedFeatures).
func UpgradeSavedState(saved *SavedState, shape *SavedShape) (*SavedState, error) {
	if err := CheckSavedFeatures(saved, shape.Features); err != nil {
		return nil, err
	}
	// A tree (format 2 or 3) names an enum by its document and a format-1 state
	// by the alias it is imported under, so each is judged against its own shape
	// (docs/adr/0045, section 2).
	first, revised := shape.First, shape.Revised
	if saved.Format() != SavedFormat1 {
		first, revised = shape.Format2First, shape.Format2Revised
	}
	switch {
	case len(saved.Revisions) == 0:
		if err := CheckSavedShape(saved, first); err != nil {
			return nil, err
		}
	case saved.Shape == first:
		return nil, refuse("the saved state names revisions of its record schemas and has the shape of a state " +
			"that names none")
	default:
		if err := CheckSavedShape(saved, revised); err != nil {
			return nil, err
		}
	}
	for _, named := range saved.Revisions {
		// A record schema by the event it declares, an enum by its key.
		var revision int
		var digests []string
		found := false
		for _, record := range shape.Records {
			if record.Event == named.Key {
				revision, digests, found = record.Revision, record.Revisions, true
				break
			}
		}
		if !found {
			for _, lineage := range shape.Enums {
				if lineage.Key == named.Key {
					revision, digests, found = lineage.Revision, lineage.Revisions, true
					break
				}
			}
		}
		if !found {
			return nil, refuse("'revisions' names '%s', which no record or enum of this machine is", named.Key)
		}
		if named.Revision > revision {
			return nil, refuse("the saved state was saved at revision %d of '%s', later than this machine's %d: a "+
				"machine does not restore what it does not know", named.Revision, named.Key, revision)
		}
		// The digest of revision r is the (r - 2)th: the first has none.
		at := named.Revision - 2
		if at < 0 || at >= len(digests) || digests[at] != named.Fields {
			return nil, refuse("revision %d of '%s' declared other members where the state was saved than it does in "+
				"this machine", named.Revision, named.Key)
		}
	}
	revisionOf := func(key string) int {
		for _, named := range saved.Revisions {
			if named.Key == key {
				return named.Revision
			}
		}
		return 1
	}
	// An enum value saved at an earlier revision of its enum is one of that
	// revision's variants. Judged on the values as saved, before a record is
	// grown by defaults, which are this machine's.
	for _, lineage := range shape.Enums {
		at := revisionOf(lineage.Key)
		var later []AddedVariant
		for _, variant := range lineage.Added {
			if variant.Since > at {
				later = append(later, variant)
			}
		}
		if len(later) == 0 {
			continue
		}
		for _, holder := range lineage.Holders {
			if err := checkEnumHolder(saved, lineage, holder, at, later); err != nil {
				return nil, err
			}
		}
	}
	// A record's field saved before the revision that widened it holds a value of
	// T, so a null there is no absence and the state is not one any build wrote.
	// Judged on the values as saved, before a record is grown by defaults, which
	// are this machine's and may be null for a field added absent.
	for _, record := range shape.Records {
		at := revisionOf(record.Event)
		var held []WidenedField
		for _, field := range record.Widened {
			if field.Since <= at && at < field.OptionalSince {
				held = append(held, field)
			}
		}
		if len(held) == 0 {
			continue
		}
		for _, holder := range record.Holders {
			if err := checkWidenedHolder(saved, record, holder, at, held); err != nil {
				return nil, err
			}
		}
	}
	variables := NewJSONObject()
	for _, id := range saved.Variables.Keys() {
		value, _ := saved.Variables.Get(id)
		variables.Set(id, value)
	}
	for _, record := range shape.Records {
		at := revisionOf(record.Event)
		var added []AddedField
		for _, field := range record.Added {
			if field.Since > at {
				added = append(added, field)
			}
		}
		if len(added) == 0 {
			continue
		}
		for _, holder := range record.Holders {
			value, held := variables.Get(holder.Variable)
			if !held {
				continue
			}
			if !holder.List {
				grown, err := grownRecord(value, holder.Variable, record, at, added)
				if err != nil {
					return nil, err
				}
				variables.Set(holder.Variable, grown)
				continue
			}
			items, isList := value.([]any)
			if !isList {
				continue
			}
			grownItems := make([]any, len(items))
			for index, item := range items {
				grown, err := grownRecord(item, fmt.Sprintf("%s[%d]", holder.Variable, index), record, at, added)
				if err != nil {
					return nil, err
				}
				grownItems[index] = grown
			}
			variables.Set(holder.Variable, grownItems)
		}
	}
	upgraded := *saved
	upgraded.Variables = variables
	return &upgraded, nil
}

// checkEnumHolder refuses a value holder holds, in saved, that names one of
// later, the variants of lineage added after at, the revision it was saved at.
// What is not a text where one is held is left for the variable's own read to
// refuse.
func checkEnumHolder(
	saved *SavedState, lineage EnumLineage, holder EnumHolder, at int, later []AddedVariant,
) error {
	value, held := saved.Variables.Get(holder.Variable)
	if !held {
		return nil
	}
	// Each value the holder holds, with what names it in a refusal.
	type heldValue struct {
		what  string
		value any
	}
	var values []heldValue
	switch {
	case holder.Field == nil:
		values = append(values, heldValue{holder.Variable, value})
	case !holder.List:
		if record, ok := value.(*JSONObject); ok && record.Has(*holder.Field) {
			member, _ := record.Get(*holder.Field)
			values = append(values, heldValue{holder.Variable + "." + *holder.Field, member})
		}
	default:
		items, _ := value.([]any)
		for index, item := range items {
			if record, ok := item.(*JSONObject); ok && record.Has(*holder.Field) {
				member, _ := record.Get(*holder.Field)
				values = append(values, heldValue{fmt.Sprintf("%s[%d].%s", holder.Variable, index, *holder.Field), member})
			}
		}
	}
	for _, held := range values {
		name, isText := held.value.(string)
		if !isText {
			continue
		}
		for _, variant := range later {
			if variant.Name == name {
				return refuse("'%s' holds '%s', which revision %d of '%s' does not declare: revision %d added it",
					held.what, name, at, lineage.Key, variant.Since)
			}
		}
	}
	return nil
}

// checkWidenedHolder refuses a null the record, or each record of the list,
// holder holds in saved has in a field of widened, the fields of record that a
// revision after at, the one it was saved at, widened to optional: at at each
// was a value of T. What is not a record where one is held, and a member the
// record lacks, is left for the variable's own read to refuse.
func checkWidenedHolder(
	saved *SavedState, record RecordLineage, holder RecordHolder, at int, widened []WidenedField,
) error {
	value, held := saved.Variables.Get(holder.Variable)
	if !held {
		return nil
	}
	if !holder.List {
		return checkWidenedRecord(value, holder.Variable, record, at, widened)
	}
	items, _ := value.([]any)
	for index, item := range items {
		if err := checkWidenedRecord(item, fmt.Sprintf("%s[%d]", holder.Variable, index), record, at, widened); err != nil {
			return err
		}
	}
	return nil
}

// checkWidenedRecord refuses the saved record value, of record saved at revision
// at, if it holds null in a field of widened; what names it in the refusal.
func checkWidenedRecord(value any, what string, record RecordLineage, at int, widened []WidenedField) error {
	members, ok := value.(*JSONObject)
	if !ok {
		return nil
	}
	for _, field := range widened {
		if member, present := members.Get(field.ID); present && member == nil {
			return refuse("'%s.%s' is null, which revision %d of '%s' holds as a value: revision %d widened it",
				what, field.ID, at, record.Event, field.OptionalSince)
		}
	}
	return nil
}

// grownRecord is the saved record value, of record saved at revision at, with
// the default of each of added, the fields later revisions added; what names it
// in a refusal. A value that is not an object is returned as it is, for the
// record's own read to refuse.
func grownRecord(value any, what string, record RecordLineage, at int, added []AddedField) (any, error) {
	members, ok := value.(*JSONObject)
	if !ok {
		return value, nil
	}
	grown := NewJSONObject()
	for _, name := range members.Keys() {
		member, _ := members.Get(name)
		grown.Set(name, member)
	}
	for _, field := range added {
		if grown.Has(field.ID) {
			return nil, refuse("'%s' holds '%s', which revision %d of '%s' does not declare: revision %d added it",
				what, field.ID, at, record.Event, field.Since)
		}
		fallback, err := ParseJSON(field.Default)
		if err != nil {
			return nil, refuse("the default of '%s' of '%s' is %s", field.ID, record.Event, err.Error())
		}
		grown.Set(field.ID, fallback)
	}
	return grown, nil
}
