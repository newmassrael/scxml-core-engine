// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) under generated Go:
// a variable is a field of the policy, every expression was lowered to Go at
// build time, and no script engine is built.
//
// The scenarios here are the ones Kotlin, Rust, C++ and the Interpreter replay —
// `sce-build/tests/fixtures/static_datamodel/scenarios/<machine>.json`, whose
// expected values are derived from the document, not observed from a backend —
// so the engines are held to one answer. A scenario is a list of steps, each an
// external event with its payload and what the machine must hold after it runs
// to quiescence: its current state and any of its published variables.
//
// The machines are the ones `scripts/materialize.sh go-static-datamodel` commits, one
// package each. Those with no scenario here are imported for their effect: a
// machine nobody built would be a machine nobody type-checked.

package static_datamodel

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"strconv"
	"testing"

	"github.com/newmassrael/sce-forge-runtime/optional"
	sce "github.com/newmassrael/sce-go-runtime"
	scegotest "github.com/newmassrael/sce-go-tests/harness"

	_ "github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_history"
	_ "github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_timers"

	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/presence_peer"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/record_list"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/record_list_parent"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/sheet_peer"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_block_ends"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_block_ends_list"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_bytes"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_bytes_wire"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_cancel_expr"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_child_host"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_child_host_hybrid"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_child_mesh"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_composed_content"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_composed_payload"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_composed_relay"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_counter"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_donedata"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_donedata_content"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_donedata_record"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_enum"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_enum_number"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_event_arrival"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_event_wildcard"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_foreach"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_forge_calls"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_history"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_host_call"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_host_call_arguments"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_host_duty"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_invoke"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_invoke_channels"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_invoke_optional"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_invoke_params"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_invoke_tree"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_invoke_string"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_lease"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_lift"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_lift_list"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_list"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_list_assign"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_list_index"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_optional"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_optional_list_payload"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_optional_record"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_optional_widened"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_overflow"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_payload"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_payload_bytes"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_payload_enum"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_payload_enum_grown"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_payload_relay"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_real"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_real32"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_list_call"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_bytes"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_call"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_enum"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_fields"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_list"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_list_fields"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_list_index"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_real"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_real32"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_record_string"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_regexp"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_render"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_schema_revision"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_content"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_delay"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_event"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_idlocation"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_namelist"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_params"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_target"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_send_type"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_state_algorithm"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_state_algorithm_enum"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_state_algorithm_optional"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_string_capacity"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_string_literal"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_text_record"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_timers"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_union"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_whole_field"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_whole_payload"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_wire_enum"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_wire_wide"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/static_wrapping_counter"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/sync_client"
	"github.com/newmassrael/sce-go-tests/integration/static_datamodel/todo_peer"
)

// dayRecord is a `record:Day` as a host reads it: each field through the reader
// the record gives it.
type dayRecord interface {
	Year() uint16
	Month() uint8
	DayOfMonth() uint8
}

// dayJSON is a day as a scenario states it: its fields by the schema's ids.
func dayJSON(day dayRecord) any {
	return map[string]any{"year": day.Year(), "month": day.Month(), "dayOfMonth": day.DayOfMonth()}
}

// daysJSON is a list of such days, in order.
func daysJSON[R dayRecord](days []R) any {
	out := make([]any, len(days))
	for i, day := range days {
		out[i] = dayJSON(day)
	}
	return out
}

// entryRecord is a `record:Entry` as a host reads it: a line's id and amount.
type entryRecord interface {
	Id() uint32
	Amount() int32
}

// entryJSON is a line as a scenario states it: its fields by the schema's ids.
func entryJSON(entry entryRecord) any {
	return map[string]any{"id": entry.Id(), "amount": entry.Amount()}
}

// entriesJSON is a list of such lines, in order.
func entriesJSON[R entryRecord](entries []R) any {
	out := make([]any, len(entries))
	for i, entry := range entries {
		out[i] = entryJSON(entry)
	}
	return out
}

// totalRecord is a `record:Total` as a host reads it: how many lines and their sum.
type totalRecord interface {
	Count() uint32
	Sum() int32
}

// totalJSON is a total as a scenario states it: its fields by the schema's ids.
func totalJSON(total totalRecord) any {
	return map[string]any{"count": total.Count(), "sum": total.Sum()}
}

// readingRecord is a `record:Reading` as a host reads it: a small integer and a
// 64-bit real.
type readingRecord interface {
	Sensor() uint8
	Value() float64
}

// readingJSON is a reading as a scenario states it: its fields by the schema's ids.
func readingJSON(reading readingRecord) any {
	return map[string]any{"sensor": reading.Sensor(), "value": reading.Value()}
}

// reading32Record is a `record:Reading32` as a host reads it: a small integer and
// a 32-bit real.
type reading32Record interface {
	Sensor() uint8
	Value() float32
}

// reading32JSON is a reading32 as a scenario states it: the single is read as the
// float64 it widens to, which is exact, since JSON would print the float32 itself.
func reading32JSON(reading reading32Record) any {
	return map[string]any{"sensor": reading.Sensor(), "value": float64(reading.Value())}
}

// framedRecord is a `record:Framed` as a host reads it: a small integer and a byte
// string of at most eight bytes.
type framedRecord interface {
	Sensor() uint8
	Frame() []byte
}

// framedJSON is a framed record as a scenario states it: its fields by the schema's
// ids, the byte string as its byte-exact Latin-1 text.
func framedJSON(framed framedRecord) any {
	return map[string]any{"sensor": framed.Sensor(), "frame": sce.BytesAsPayloadText(framed.Frame())}
}

// framedsJSON is a list of such records, in order.
func framedsJSON[R framedRecord](frameds []R) any {
	out := make([]any, len(frameds))
	for i, framed := range frameds {
		out[i] = framedJSON(framed)
	}
	return out
}

// labelledRecord is a `record:Labelled` as a host reads it: a small integer and a
// string of at most eight UTF-8 bytes.
type labelledRecord interface {
	Sensor() uint8
	Label() string
}

// labelledJSON is a labelled record as a scenario states it: its fields by the
// schema's ids.
func labelledJSON(labelled labelledRecord) any {
	return map[string]any{"sensor": labelled.Sensor(), "label": labelled.Label()}
}

// labelledsJSON is a list of such records, in order.
func labelledsJSON[R labelledRecord](labelleds []R) any {
	out := make([]any, len(labelleds))
	for i, labelled := range labelleds {
		out[i] = labelledJSON(labelled)
	}
	return out
}

// A 64-bit integer as a scenario states it: the text of its digits, since a JSON
// number past 2^53 is not the integer it spells in every reader.
func digits(value uint64) string { return strconv.FormatUint(value, 10) }

func signedDigits(value int64) string { return strconv.FormatInt(value, 10) }

// slotRecord is a `record:Slot` (sce:std/text/text_slot) as a host reads it: a
// place, the version of the write that put its text there, and a text of at most
// thirty-two UTF-8 bytes.
type slotRecord interface {
	Slot() uint32
	Version() int64
	Text() string
}

// slotJSON is a slot record as a scenario states it: its fields by the schema's
// ids, the version as the text of its digits.
func slotJSON(slot slotRecord) any {
	return map[string]any{"slot": slot.Slot(), "version": signedDigits(slot.Version()), "text": slot.Text()}
}

// slotsJSON is a list of such records, in order.
func slotsJSON[R slotRecord](slots []R) any {
	out := make([]any, len(slots))
	for i, slot := range slots {
		out[i] = slotJSON(slot)
	}
	return out
}

// hlcRecord is a `record:Hlc` (sce:std/merge/hlc_timestamp) as a host reads it: a
// hybrid logical clock's wall time, counter and node.
type hlcRecord interface {
	WallTime() int64
	Counter() uint32
	NodeId() uint64
}

// hlcJSON is a stamp as a scenario states it: its fields by the schema's ids.
func hlcJSON(stamp hlcRecord) any {
	return map[string]any{"wallTime": signedDigits(stamp.WallTime()), "counter": stamp.Counter(), "nodeId": digits(stamp.NodeId())}
}

// lwwCellRecord is a `record:LwwCell` (sce:std/merge/lww_cell) as a host reads it:
// where the cell is, what it holds (a number, or a formula over two operands) and
// the stamp of the write that put it there.
type lwwCellRecord interface {
	hlcRecord
	Row() uint64
	Col() uint64
	Value() int64
	Op() uint8
	ARef() bool
	ARow() uint64
	ACol() uint64
	AVal() int64
	BRef() bool
	BRow() uint64
	BCol() uint64
	BVal() int64
}

// lwwCellsJSON is a list of such cells, in order.
func lwwCellsJSON[R lwwCellRecord](cells []R) any {
	out := make([]any, len(cells))
	for i, cell := range cells {
		out[i] = map[string]any{
			"row": digits(cell.Row()), "col": digits(cell.Col()), "value": signedDigits(cell.Value()),
			"wallTime": signedDigits(cell.WallTime()), "counter": cell.Counter(), "nodeId": digits(cell.NodeId()),
			"op":   cell.Op(),
			"aRef": cell.ARef(), "aRow": digits(cell.ARow()), "aCol": digits(cell.ACol()), "aVal": signedDigits(cell.AVal()),
			"bRef": cell.BRef(), "bRow": digits(cell.BRow()), "bCol": digits(cell.BCol()), "bVal": signedDigits(cell.BVal()),
		}
	}
	return out
}

// sheetShownRecord is a `record:Shown` (sce:std/merge/sheet_shown) as a host reads
// it: a place of the sheet, the number it shows and the fault when it shows none.
type sheetShownRecord interface {
	Row() uint64
	Col() uint64
	Value() int64
	Fault() uint8
}

// sheetShownJSON is a list of such records, in order.
func sheetShownJSON[R sheetShownRecord](shown []R) any {
	out := make([]any, len(shown))
	for i, record := range shown {
		out[i] = map[string]any{
			"row": digits(record.Row()), "col": digits(record.Col()),
			"value": signedDigits(record.Value()), "fault": record.Fault(),
		}
	}
	return out
}

// rgaNodeRecord is a `record:RgaNode` (sce:std/merge/rga_node) as a host reads it:
// an element's id and the id of the one it was put in after.
type rgaNodeRecord interface {
	Key() uint64
	After() uint64
}

// rgaNodesJSON is a list of such elements, in order.
func rgaNodesJSON[R rgaNodeRecord](nodes []R) any {
	out := make([]any, len(nodes))
	for i, node := range nodes {
		out[i] = map[string]any{"key": digits(node.Key()), "after": digits(node.After())}
	}
	return out
}

// rgaGoneRecord is a `record:RgaGone` (sce:std/merge/rga_gone) as a host reads it:
// the id of an element taken out and the node that took it out.
type rgaGoneRecord interface {
	Key() uint64
	By() uint64
}

// rgaGonesJSON is a list of such removals, in order.
func rgaGonesJSON[R rgaGoneRecord](gones []R) any {
	out := make([]any, len(gones))
	for i, gone := range gones {
		out[i] = map[string]any{"key": digits(gone.Key()), "by": digits(gone.By())}
	}
	return out
}

// orsetEntryRecord is a `record:Entry` (sce:std/merge/orset_entry) as a host reads
// it: the element, and the stamp of the add that put it there.
type orsetEntryRecord interface {
	hlcRecord
	Element() uint64
}

// presenceEntryRecord is a `record:Seen` (presence_seen) as a host reads it: a
// client an entry of the list of who is online is for, the latest heartbeat stamp
// the copy holds for it, and the renewal of the entry that stamp belongs to.
type presenceEntryRecord interface {
	Client() uint32
	Last() int64
	Gen() uint32
}

// presenceEntriesJSON is a list of such entries, in order. The stamp is 64-bit and
// crosses as its digits.
func presenceEntriesJSON[R presenceEntryRecord](entries []R) any {
	out := make([]any, len(entries))
	for i, entry := range entries {
		out[i] = map[string]any{"client": entry.Client(), "last": signedDigits(entry.Last()), "gen": entry.Gen()}
	}
	return out
}

// orsetEntriesJSON is a list of such entries, in order.
func orsetEntriesJSON[R orsetEntryRecord](entries []R) any {
	out := make([]any, len(entries))
	for i, entry := range entries {
		out[i] = map[string]any{
			"element": digits(entry.Element()), "wallTime": signedDigits(entry.WallTime()),
			"counter": entry.Counter(), "nodeId": digits(entry.NodeId()),
		}
	}
	return out
}

// todoValueRecord is a `record:Value` (sce:std/merge/mv_value) as a host reads it: which
// to-do, which field of it, the number and the text the field holds, and the
// stamp of the write that put them there.
type todoValueRecord interface {
	hlcRecord
	Id() uint64
	Field() uint64
	Value() int64
	Text() string
}

// todoValuesJSON is a list of such values, in order.
func todoValuesJSON[R todoValueRecord](values []R) any {
	out := make([]any, len(values))
	for i, value := range values {
		out[i] = map[string]any{
			"id": digits(value.Id()), "field": digits(value.Field()), "value": signedDigits(value.Value()),
			"text": value.Text(), "wallTime": signedDigits(value.WallTime()),
			"counter": value.Counter(), "nodeId": digits(value.NodeId()),
		}
	}
	return out
}

// occurrenceRecord is a `record:Occurrence` (event_occurrence) as a host reads it: one
// occurrence of a scheduled to-do in an agenda, its start and end as instants.
type occurrenceRecord interface {
	Id() uint64
	Start() int64
	End() int64
	Nth() uint32
	Conflict() uint8
}

// occurrencesJSON is a list of such occurrences, in order.
func occurrencesJSON[R occurrenceRecord](occurrences []R) any {
	out := make([]any, len(occurrences))
	for i, occurrence := range occurrences {
		out[i] = map[string]any{
			"id": digits(occurrence.Id()), "start": signedDigits(occurrence.Start()),
			"end": signedDigits(occurrence.End()), "nth": occurrence.Nth(),
			"conflict": occurrence.Conflict(),
		}
	}
	return out
}

// scenarioDir is where the scenarios live, from this package's directory.
const scenarioDir = "../../../../../sce-build/tests/fixtures/static_datamodel/scenarios"

// machine is one generated machine as a scenario sees it: events by their
// document name, and the published variables by theirs.
type machine struct {
	send func(name, data string)
	// resolves is whether an event arriving under `name` reaches the machine at
	// all, as the engine decides it (§scxml-3.12.1) — false is a name it drops.
	resolves func(name string) bool
	// advance moves the machine's time on by `us` microseconds and runs what that
	// made due: the machine runs on a manual clock, so a wait is the one a step
	// names, in whichever unit it states it (stepWaitUs).
	advance func(us int64)
	state   func() string
	// configuration is every active state, a compound or a parallel one with the
	// atomic ones below it, by the id the document gives it.
	configuration func() []string
	ended         func() bool
	donedata      func() string
	variables     map[string]func() any
	// hostCalls is what the machine asked of its host since it was last asked,
	// oldest first, each as a scenario's `host_calls` writes it: the name the
	// document gives the action and its arguments in the order the document gives
	// them. Nil for a machine whose host is not one that records.
	hostCalls func() []any
	// childHosts is the child hosts the machine's host was asked for since it was
	// last asked, oldest asked first, and what each child asked of its host, each
	// as a scenario's `child_hosts` writes it (childHostBook.take). Nil for a
	// machine whose children are not given hosts that record.
	childHosts func() []any
	// sent is what the machine sent its Mesh peers (a `<send target="#name">`)
	// since it was last asked, oldest first, each as a scenario's `sent` writes it:
	// the target as the document writes it, the event's name, and the event's data
	// where it has any. Nil for a machine whose driver records none.
	sent func() []any
	// deliver hands a peer's event to the running child session of `path` (a
	// path of invoke ids joined by `/`) through the Mesh router the child was
	// given, and runs the rounds that let the parent apply it; false when no
	// child of that path is running. Nil for a machine whose driver gives its
	// children no routers.
	deliver func(path, name, data string) bool
	// restore saves the machine, discards it and restores it from the text, so a
	// step that says `restore` states what the restored machine does next
	// (docs/adr/0045, section 8). Nil for a machine whose driver does not restore,
	// which fails such a step.
	restore func()
	// input writes the host's row: from the next turn on, the machine's input
	// `name` is answered by `value`, as a scenario's `inputs` writes it, with no
	// call into the machine (docs/adr/0172, D2). Nil for a machine whose host
	// answers no input, which fails a scenario that gives one.
	input func(name string, value json.RawMessage) error
	// start starts a machine its driver prepared and did not start, once the
	// host's row holds what the scenario gives before the start, which the
	// start's turn samples. Nil for a machine its driver started.
	start func()
}

// childRouters is the routers a driver gives the child sessions of the machine
// it drives (SCE_MESH.md, Child Sessions in Mesh): its factory answers a router
// for every child, which writes what the child sends into the machine's list
// under the path of invoke ids that started it and the start of that path,
// holds what a step's `invoke` hands the child until the parent applies it, and
// answers for the child's own children under `<path>/<invoke>`.
type childRouters struct {
	sent    *[]any
	starts  map[string]int
	running map[string]*childRouter
}

// open is a router for a new start of `path`, which is now the session the
// path is running.
func (c *childRouters) open(path string) sce.ChildMeshRouter {
	c.starts[path]++
	router := &childRouter{book: c, path: path, start: c.starts[path]}
	c.running[path] = router
	return router
}

// deliver hands `event`, with `data` as its `_event.data`, to the running child
// of `path`; false when no child of that path is running.
func (c *childRouters) deliver(path, event, data string) bool {
	router, ok := c.running[path]
	if !ok {
		return false
	}
	router.inbox = append(router.inbox, sce.MeshCall{
		Kind:     sce.MeshCallRaise,
		Name:     event,
		Metadata: sce.EventMetadata{Data: data, EventType: sce.EventTypeExternal},
	})
	return true
}

// childRouter is the router of one start of one child.
type childRouter struct {
	book  *childRouters
	path  string
	start int
	inbox []sce.MeshCall
}

// Send writes the child's send down as the machine's own are written, with the
// child's path and start; the peer is not there, so nothing answers.
func (r *childRouter) Send(request sce.HostSendRequest) []sce.HostSendResponse {
	entry := sentToPeer(request).(map[string]any)
	entry["invoke"] = r.path
	entry["start"] = r.start
	*r.book.sent = append(*r.book.sent, entry)
	return nil
}

// Invoke starts a request the child makes and never answers it: no peer is
// there to answer.
func (r *childRouter) Invoke(sce.HostInvokeEvent) *sce.HostInvokeResponse { return nil }

// TakeCalls answers what a step handed the child since it was last asked.
func (r *childRouter) TakeCalls() []sce.MeshCall {
	calls := r.inbox
	r.inbox = nil
	return calls
}

// Detach ends the session: a step that names the path fails until the path
// starts a child again.
func (r *childRouter) Detach() {
	if r.book.running[r.path] == r {
		delete(r.book.running, r.path)
	}
}

// ChildRouter answers the router of a child this child starts.
func (r *childRouter) ChildRouter(invokeID, _ string) sce.ChildMeshRouter {
	return r.book.open(r.path + "/" + invokeID)
}

// sentToPeer is one Mesh send as a scenario's `sent` writes it. The data is the
// JSON value the request's text spells; a text that is not JSON is kept under a
// member no scenario states, so the step that reads it fails on it.
func sentToPeer(request sce.HostSendRequest) any {
	entry := map[string]any{"target": request.Target, "event": request.EventName}
	if request.EventData != "" {
		var data any
		if err := json.Unmarshal([]byte(request.EventData), &data); err != nil {
			entry["data that is not JSON"] = request.EventData
		} else {
			entry["data"] = data
		}
	}
	return entry
}

// settleTicks is how many rounds a host gives a machine that needs `Tick` after
// an event before it reads the machine back. The engine reports no point at
// which it has settled, so a host runs rounds: a child session takes an event
// the parent forwarded in one round and its end reaches the parent in the next,
// which is two for each level of child. Five is what the other backends' suites
// give a machine, and a round that finds nothing to do changes nothing.
const settleTicks = 5

// drive starts `policy` with the router that records what it sends its peers, and
// returns it as a machine.
func drive[S interface {
	comparable
	String() string
}, E comparable](policy sce.StatePolicy[S, E], variables map[string]func() any) machine {
	return driveRouted(policy, variables, true)
}

// driveRouted starts `policy`, with the routers that record when `routed`, and
// returns it as a machine. Not `routed` is how a host that attached no link starts
// it: with no Mesh router and no factory for its children, so every send to a peer
// is refused where it is made (docs/adr/0046, section 4); such a machine replays a
// scenario that says `"router": false`, and records no send.
func driveRouted[S interface {
	comparable
	String() string
}, E comparable](policy sce.StatePolicy[S, E], variables map[string]func() any, routed bool) machine {
	driven := prepareRouted(policy, variables, routed)
	driven.start()
	driven.start = nil
	return driven
}

// prepare is drive with the start left to the scenario: replay starts the
// machine once the host's row holds the inputs the scenario gives before the
// start, so the start's turn samples them (docs/adr/0172, D2).
func prepare[S interface {
	comparable
	String() string
}, E comparable](policy sce.StatePolicy[S, E], variables map[string]func() any) machine {
	return prepareRouted(policy, variables, true)
}

// prepareRouted is driveRouted with the start left to the machine's `start`.
func prepareRouted[S interface {
	comparable
	String() string
}, E comparable](policy sce.StatePolicy[S, E], variables map[string]func() any, routed bool) machine {
	engine := sce.NewEngine[S, E](policy)
	engine.SetClock(sce.NewManualClock(0))
	// A machine with no Mesh router fails each send to a peer as error.execution,
	// so the router that records them is in place before the machine starts: what
	// its start sends belongs to the first step. A machine that sends to no peer
	// never reaches it.
	var sent []any
	// A child session the machine starts is given a router of its own by the
	// factory its host registers (SCE_MESH.md, Child Sessions in Mesh), never the
	// machine's: what a child sends is written into the same list, told by the
	// invoke that started it and the start.
	children := &childRouters{sent: &sent, starts: map[string]int{}, running: map[string]*childRouter{}}
	if routed {
		engine.RegisterMeshRouter(func(request sce.HostSendRequest) []sce.HostSendResponse {
			sent = append(sent, sentToPeer(request))
			return nil
		})
		engine.RegisterChildMeshRouters(func(invokeID, _ string) sce.ChildMeshRouter {
			return children.open(invokeID)
		})
	}
	// The generated policy says which call the machine needs: `Step` drains the
	// queues and nothing else, and a machine with a delayed send or a child
	// session is driven by `Tick`, which also runs those.
	scheduled, needsScheduler := any(policy).(interface{ NeedsEventScheduler() bool })
	needsScheduler = needsScheduler && scheduled.NeedsEventScheduler()
	settle := func() {
		if !needsScheduler {
			engine.Step()
			return
		}
		for i := 0; i < settleTicks; i++ {
			engine.Tick()
		}
	}
	driven := machine{
		start: func() {
			// A `sce-static` machine runs no script engine, so its start has no
			// script session to be refused for.
			if err := engine.Initialize(); err != nil {
				panic(err)
			}
			// A machine that starts a child session in its first state has that
			// child running, and maybe ended, before any event arrives; it is read
			// as the events leave it, after the rounds that take.
			if needsScheduler {
				settle()
			}
		},
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settle()
		},
		deliver: func(path, name, data string) bool {
			if !children.deliver(path, name, data) {
				return false
			}
			settle()
			return true
		},
		advance: engine.AdvanceTimeUs,
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		// The current state is the atomic one: a compound state is active for as
		// long as one of its children is, and is no more where the machine is.
		state: func() string {
			var atomic []S
			for _, state := range engine.GetActiveStates() {
				if !policy.IsCompoundState(state) {
					atomic = append(atomic, state)
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0].String()
		},
		configuration: func() []string {
			var ids []string
			for _, state := range engine.GetActiveStates() {
				ids = append(ids, state.String())
			}
			return ids
		},
		ended:     engine.IsInFinalState,
		donedata:  engine.DonedataAtFinal,
		variables: variables,
		// The sends made since it was last called, oldest first, and forgets them.
		sent: func() []any {
			taken := sent
			sent = nil
			if taken == nil {
				return []any{}
			}
			return taken
		},
	}
	// A machine given no router records no send and reaches no child.
	if !routed {
		driven.sent = nil
		driven.deliver = nil
	}
	return driven
}

// elements is a slice as the list of its elements — a `[]uint8` is a list of
// numbers here, not the byte string JSON would write it as.
func elements(value any) any {
	v := reflect.ValueOf(value)
	if v.Kind() != reflect.Slice {
		return value
	}
	out := make([]any, v.Len())
	for i := range out {
		out[i] = elements(v.Index(i).Interface())
	}
	return out
}

// asJSON is `value` as the scenario writes it: a JSON value, so a `uint32` and
// the number a scenario states compare equal whatever their Go types.
func asJSON(t *testing.T, value any) any {
	t.Helper()
	text, err := json.Marshal(elements(value))
	if err != nil {
		t.Fatalf("a variable is not JSON: %v", err)
	}
	var out any
	if err := json.Unmarshal(text, &out); err != nil {
		t.Fatalf("a variable's JSON does not read back: %v", err)
	}
	return out
}

// stepWaitUs is the microseconds a step moves its machine's clock on by, and
// whether it moves any: its `advance_us`, or its `advance_ms` a thousand to one,
// held at the largest count (docs/adr/0134). A step states its wait once, so one
// that states both members is an error.
func stepWaitUs(ms, us *int64) (int64, bool, error) {
	const most = int64(^uint64(0) >> 1)
	switch {
	case ms != nil && us != nil:
		return 0, false, errors.New("the step states its wait twice, as `advance_ms` and as `advance_us`")
	case us != nil:
		return *us, true, nil
	case ms != nil:
		if *ms > most/1000 {
			return most, true, nil
		}
		return *ms * 1000, true, nil
	}
	return 0, false, nil
}

// A step's wait is its microseconds whichever member states it, none for a step
// that moves no time, and an error for one that states both. Red if
// `advance_us` is read as milliseconds, or `advance_ms` as microseconds.
func TestAStepsWaitIsItsMicrosecondsFromEitherMember(t *testing.T) {
	whole := func(n int64) *int64 { return &n }
	for _, c := range []struct {
		ms, us *int64
		want   int64
		waits  bool
	}{
		{nil, whole(199999), 199999, true},
		{whole(5), nil, 5000, true},
		{whole(int64(^uint64(0) >> 1)), nil, int64(^uint64(0) >> 1), true},
		{nil, nil, 0, false},
	} {
		got, waits, err := stepWaitUs(c.ms, c.us)
		if err != nil || got != c.want || waits != c.waits {
			t.Errorf("stepWaitUs: got %d, %v, %v; want %d, %v", got, waits, err, c.want, c.waits)
		}
	}
	if _, _, err := stepWaitUs(whole(1), whole(1000)); err == nil {
		t.Error("a step that states its wait in both units was read")
	}
}

// replay runs scenario `name` against `m`. Every step names an event (or none,
// for the machine as started) and what it must hold afterwards. A name no event
// of the machine matches is a misspelt step unless the step says it expects the
// drop (`"dropped": true`), which is then what is held.
func replay(t *testing.T, name string, m machine) {
	t.Helper()
	file, err := os.ReadFile(filepath.Join(scenarioDir, name+".json"))
	if err != nil {
		t.Fatalf("scenario %s is not readable: %v", name, err)
	}
	text, err := readScenarioText(file)
	if err != nil {
		t.Fatalf("scenario %s is not a scenario: %v", name, err)
	}
	var scenario struct {
		// Router is false for the scenario of a machine whose host attached no link
		// (docs/adr/0046, section 4), which its driver gives no router.
		Router *bool `json:"router"`
		// Inputs is the host's row before the start: what the host answers each
		// input the machine declares by when the start's turn samples it.
		Inputs map[string]json.RawMessage `json:"inputs"`
		Steps  []struct {
			Note      string          `json:"note"`
			Restore   bool            `json:"restore"`
			Event     *string         `json:"event"`
			Invoke    *string         `json:"invoke"`
			AdvanceMs *int64          `json:"advance_ms"`
			AdvanceUs *int64          `json:"advance_us"`
			Dropped   bool            `json:"dropped"`
			Data      json.RawMessage `json:"data"`
			Expect    struct {
				State         *string        `json:"state"`
				Configuration []string       `json:"configuration"`
				Ended         bool           `json:"ended"`
				Donedata      any            `json:"donedata"`
				Variables     map[string]any `json:"variables"`
				HostCalls     *[]any         `json:"host_calls"`
				ChildHosts    *[]any         `json:"child_hosts"`
				Sent          *[]any         `json:"sent"`
			} `json:"expect"`
			// Inputs is the host's row from this step on, written before the
			// step's time or event so the turns the step opens read it.
			Inputs map[string]json.RawMessage `json:"inputs"`
		} `json:"steps"`
	}
	if err := json.Unmarshal(text, &scenario); err != nil {
		t.Fatalf("scenario %s is not a scenario: %v", name, err)
	}
	if len(scenario.Steps) == 0 {
		t.Fatalf("scenario %s has no steps, which judges nothing", name)
	}
	// A scenario that gives its machine no router is replayed by a driver that
	// registered none (driveRouted, not routed): one that records sends registered a
	// router, and would replay another machine.
	if scenario.Router != nil && !*scenario.Router && (m.sent != nil || m.deliver != nil) {
		t.Fatalf("scenario %s gives the machine no Mesh router, and this driver gave it one", name)
	}
	// What the host holds for each input the machine declares, which the machine
	// samples as each turn opens (docs/adr/0172, D2): the scenario's before the
	// start, and a step's from that step on.
	give := func(where string, inputs map[string]json.RawMessage) {
		if len(inputs) > 0 && m.input == nil {
			t.Fatalf("%s: this driver's host answers no input, so it cannot give one", where)
		}
		for input, value := range inputs {
			if err := m.input(input, value); err != nil {
				t.Fatalf("%s: %v", where, err)
			}
		}
	}
	if len(scenario.Inputs) > 0 && m.start == nil {
		t.Fatalf("scenario %s gives inputs before the start, and this driver started the machine already", name)
	}
	give(name, scenario.Inputs)
	if m.start != nil {
		m.start()
	}
	for n, step := range scenario.Steps {
		where := func() string { return fmt.Sprintf("%s step %d: %s", name, n, step.Note) }
		// The machine is saved and restored before the step's event or time, so
		// what the step then expects is what the restored one does.
		if step.Restore {
			if m.restore == nil {
				t.Fatalf("%s: this driver does not restore, so it cannot run a step that does", where())
			}
			m.restore()
		}
		give(where(), step.Inputs)
		if us, waits, err := stepWaitUs(step.AdvanceMs, step.AdvanceUs); err != nil {
			t.Fatalf("%s: %v", where(), err)
		} else if waits {
			m.advance(us)
		}
		if step.Event != nil {
			data := ""
			if len(step.Data) > 0 {
				data = string(step.Data)
			}
			switch {
			// A peer's event for the running child of that invoke, handed to the
			// router the child was given; the machine applies it when it next
			// drives the child. The child's events are not the machine's, so the
			// machine is not asked whether it matches. A driver that gives
			// children no routers fails the step.
			case step.Invoke != nil && m.deliver == nil:
				t.Errorf("%s: this driver gives children no routers, so it cannot send `%s` to `%s`", where(), *step.Event, *step.Invoke)
			case step.Invoke != nil:
				if !m.deliver(*step.Invoke, *step.Event, data) {
					t.Errorf("%s: no child of `%s` is running to be sent `%s`", where(), *step.Invoke, *step.Event)
				}
			default:
				if m.resolves(*step.Event) == step.Dropped {
					t.Errorf("%s: the machine's events %s `%s`", where(), map[bool]string{true: "match", false: "do not match"}[step.Dropped], *step.Event)
				}
				m.send(*step.Event, data)
			}
		}
		// What the machine asked of its host in this step. Read on every step so
		// that a step which states nothing does not hand its calls to the next, and
		// a step that states some needs a driver that records them.
		var asked any
		if m.hostCalls != nil {
			asked = asJSON(t, m.hostCalls())
		}
		if step.Expect.HostCalls != nil {
			if m.hostCalls == nil {
				t.Errorf("%s: this driver records no host calls, so it cannot hold a step to them", where())
			} else if !reflect.DeepEqual(asked, any(*step.Expect.HostCalls)) {
				t.Errorf("%s: the machine asked its host %v, not %v", where(), asked, *step.Expect.HostCalls)
			}
		}
		// The child hosts the machine's host was asked for in this step, and what
		// each child asked of its host, read and held for the same reason.
		var children any
		if m.childHosts != nil {
			children = asJSON(t, m.childHosts())
		}
		if step.Expect.ChildHosts != nil {
			if m.childHosts == nil {
				t.Errorf("%s: this driver records no child hosts, so it cannot hold a step to them", where())
			} else if !reflect.DeepEqual(children, any(*step.Expect.ChildHosts)) {
				t.Errorf("%s: the child hosts were %v, not %v", where(), children, *step.Expect.ChildHosts)
			}
		}
		// What the machine sent its Mesh peers in this step, read on every step for
		// the reason the host calls are. The order of the sends is part of the
		// answer; the order a send's data spells its members in is not, and both
		// sides are JSON values here.
		var sent any
		if m.sent != nil {
			sent = asJSON(t, m.sent())
		}
		if step.Expect.Sent != nil {
			if m.sent == nil {
				t.Errorf("%s: this driver records no sends to peers, so it cannot hold a step to them", where())
			} else if !reflect.DeepEqual(sent, any(*step.Expect.Sent)) {
				t.Errorf("%s: the machine sent its peers %v, not %v", where(), sent, *step.Expect.Sent)
			}
		}
		if step.Expect.Ended {
			if !m.ended() {
				t.Errorf("%s: the machine ended in a top-level <final>", where())
			}
			// What its <donedata> left for the invoking parent, as the JSON the
			// parent reads: the pairs that were carried, and no other, or the
			// string an inline <content> spells.
			if step.Expect.Donedata != nil {
				var got any
				if err := json.Unmarshal([]byte(m.donedata()), &got); err != nil {
					t.Errorf("%s: the donedata %q is not JSON: %v", where(), m.donedata(), err)
				} else if !reflect.DeepEqual(got, step.Expect.Donedata) {
					t.Errorf("%s: the donedata is %v, not %v", where(), got, step.Expect.Donedata)
				}
			}
			continue
		}
		if step.Expect.State != nil {
			if got := m.state(); got != *step.Expect.State {
				t.Errorf("%s: the current state is %q, not %q", where(), got, *step.Expect.State)
			}
		}
		// The configuration is a set: the order the machine lists its active
		// states in is not part of the answer.
		if step.Expect.Configuration != nil {
			got := append([]string(nil), m.configuration()...)
			want := append([]string(nil), step.Expect.Configuration...)
			sort.Strings(got)
			sort.Strings(want)
			if !reflect.DeepEqual(got, want) {
				t.Errorf("%s: the active states are %v, not %v", where(), got, want)
			}
		}
		for variable, want := range step.Expect.Variables {
			read, ok := m.variables[variable]
			if !ok {
				t.Errorf("%s: the driver publishes no variable %q", where(), variable)
				continue
			}
			if got := asJSON(t, read()); !reflect.DeepEqual(got, want) {
				t.Errorf("%s: variable %q is %v, not %v", where(), variable, got, want)
			}
		}
	}
}

// unexportedUint reads an integer field a machine keeps to itself — a variable
// not declared published has no reader, so that renaming it never changes what
// a host was written against — as the scenario names it. Reading is all the
// reflection does.
func unexportedUint(policy any, field string) uint64 {
	return reflect.ValueOf(policy).Elem().FieldByName(field).Uint()
}

func counter() machine {
	policy := static_counter.NewStaticCounterPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return drive[static_counter.StaticCounterState, static_counter.StaticCounterEvent](&policy, map[string]func() any{
		"count": func() any { return policy.Count() },
		"ready": func() any { return policy.Ready() },
	})
}

// A counter counts to its flag and lets go: guards, `<assign>`, `<if>` and
// `<elseif>` are native, and `In()` asks the machine's own configuration.
func TestTheCounterCountsToItsFlagAndLetsGo(t *testing.T) {
	replay(t, "static_counter", counter())
}

func TestTheCounterStopsAtItsBoundAndRefusesGo(t *testing.T) {
	replay(t, "static_counter_bound", counter())
}

// An event arrives by name from outside the document, so the names it can
// arrive under are open (§scxml-3.12.1): a name the document never writes
// reaches the transition whose descriptor is a token prefix of it, and one no
// descriptor matches is dropped.
func TestAnEventArrivesUnderANameTheDocumentDoesNotWrite(t *testing.T) {
	policy := static_event_arrival.NewStaticEventArrivalPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_event_arrival", drive[static_event_arrival.StaticEventArrivalState, static_event_arrival.StaticEventArrivalEvent](&policy, map[string]func() any{
		"requests": func() any { return policy.Requests() },
		"specials": func() any { return policy.Specials() },
	}))
}

// ...and where the document listens with `event="*"`, a name no descriptor it
// writes extends is delivered as the wildcard event instead of being dropped.
func TestAnEventArrivesUnderANameOnlyTheWildcardTakes(t *testing.T) {
	policy := static_event_wildcard.NewStaticEventWildcardPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_event_wildcard", drive[static_event_wildcard.StaticEventWildcardState, static_event_wildcard.StaticEventWildcardEvent](&policy, map[string]func() any{
		"requests": func() any { return policy.Requests() },
		"strays":   func() any { return policy.Strays() },
	}))
}

// A checked integer operation that overflows is a failure, not a wrapped value
// (§scxml-3.4.1): the variable keeps what it held, `error.execution` is raised,
// and a guard over the overflowing sum is false.
func TestAnOverflowingOperationFailsInsteadOfWrapping(t *testing.T) {
	policy := static_overflow.NewStaticOverflowPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_overflow", drive[static_overflow.StaticOverflowState, static_overflow.StaticOverflowEvent](&policy, map[string]func() any{
		"level":    func() any { return policy.Level() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A wrapping or a saturating integer operation never fails (docs/adr/0063):
// the counter wraps past its width, the level holds at its bound, a guard over
// a wrapping difference is true, and none raises `error.execution`.
func TestAWrappingOrSaturatingOperationRaisesNothing(t *testing.T) {
	policy := static_wrapping_counter.NewStaticWrappingCounterPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_wrapping_counter", drive[static_wrapping_counter.StaticWrappingCounterState, static_wrapping_counter.StaticWrappingCounterEvent](&policy, map[string]func() any{
		"ticks":    func() any { return policy.Ticks() },
		"fuel":     func() any { return policy.Fuel() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// An event's typed payload is read in a guard and in assignments, and a
// computation that does not fit skips its assignment and says so. The payload
// goes in as the JSON text every other producer fills, and the machine lifts the
// typed fields out of it.
func TestAnEventsTypedPayloadIsReadInAGuardAndInContent(t *testing.T) {
	policy := static_payload.NewStaticPayloadPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_payload", drive[static_payload.StaticPayloadState, static_payload.StaticPayloadEvent](&policy, map[string]func() any{
		"day":        func() any { return policy.Day() },
		"late":       func() any { return policy.Late() },
		"sinceEpoch": func() any { return policy.SinceEpoch() },
		"refusals":   func() any { return policy.Refusals() },
	}))
}

// An event's payload carries an enum field, the variant's declared name: a guard
// compares it to a variant and an assignment stores it in a variable of the enum.
func TestAnEventsPayloadCarriesAnEnumField(t *testing.T) {
	policy := static_payload_enum.NewStaticPayloadEnumPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_payload_enum", drive[static_payload_enum.StaticPayloadEnumState, static_payload_enum.StaticPayloadEnumEvent](&policy, map[string]func() any{
		"layout": func() any { return policy.Layout().String() },
		"zoom":   func() any { return policy.Zoom() },
		"agenda": func() any { return policy.Agenda() },
		"shown":  func() any { return policy.Shown() },
	}))
}

// An event's payload carries an enum field beside a list of records its schema's
// second revision added: the field is a value of its enum there too, compared to a
// variant and to a variable of the enum and stored in that variable.
func TestAnEnumFieldBesideAListIsAValueOfItsEnum(t *testing.T) {
	policy := static_payload_enum_grown.NewStaticPayloadEnumGrownPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_payload_enum_grown", drive[static_payload_enum_grown.StaticPayloadEnumGrownState, static_payload_enum_grown.StaticPayloadEnumGrownEvent](&policy, map[string]func() any{
		"layout":   func() any { return policy.Layout().String() },
		"agendas":  func() any { return policy.Agendas() },
		"changes":  func() any { return policy.Changes() },
		"marks":    func() any { return policy.Marks() },
		"shown":    func() any { return policy.Shown() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// The payload of the event a transition is on is carried on as the <param>s of
// a <send>: an enum field as the name its enum declares and an integer, read
// where the send runs.
func TestThePayloadOfAnEventIsCarriedOnAsParams(t *testing.T) {
	policy := static_payload_relay.NewStaticPayloadRelayPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_payload_relay", drive[static_payload_relay.StaticPayloadRelayState, static_payload_relay.StaticPayloadRelayEvent](&policy, map[string]func() any{
		"layout":   func() any { return policy.Layout().String() },
		"zoom":     func() any { return policy.Zoom() },
		"relays":   func() any { return policy.Relays() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// W3C SCXML 3.12.2 / 4.9: content that reads a payload a delivery did not carry
// is an execution error, which stops the block before any of it runs. A day was
// picked first, so what the content would have written from a payload that is
// not there — `late` false, `day` the field's zero — is told from what the
// machine already held.
func TestADeliveryWithoutThePayloadRunsNoneOfTheContent(t *testing.T) {
	policy := static_payload.NewStaticPayloadPolicy()
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_payload.StaticPayloadState, static_payload.StaticPayloadEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	engine.RaiseExternalByName("day.picked", `{"year": 2026, "month": 9, "dayOfMonth": 20}`)
	engine.Step()
	if policy.Day() != 20 || !policy.Late() {
		t.Fatalf("a day after the fifteenth was picked: day = %d, late = %v", policy.Day(), policy.Late())
	}

	engine.RaiseExternalByName("day.picked", "")
	engine.Step()
	if policy.Day() != 20 || !policy.Late() {
		t.Errorf("no field was assigned: day = %d, late = %v, want 20 and true", policy.Day(), policy.Late())
	}
}

// An event of a longer name that the descriptor of a typed event also matches
// carries no payload of that event, so the content that reads one does not run:
// nothing is relayed, where the zeros of a payload that is not there would be.
// No delivery was refused, so no error is raised either.
func TestAnEventOfALongerNameRunsNoneOfTheContentThatReadsThePayload(t *testing.T) {
	policy := static_payload_relay.NewStaticPayloadRelayPolicy()
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_payload_relay.StaticPayloadRelayState, static_payload_relay.StaticPayloadRelayEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	engine.RaiseExternalByName("view.again", "")
	engine.Step()
	if policy.Relays() != 0 || policy.Zoom() != 0 || policy.Refusals() != 0 {
		t.Errorf("no payload was read: relays = %d, zoom = %d, refusals = %d, want 0 of each", policy.Relays(), policy.Zoom(), policy.Refusals())
	}

	engine.RaiseExternalByName("view.shown", `{"layout": "week", "zoom": 2}`)
	engine.Step()
	if policy.Relays() != 1 || policy.Zoom() != 3 {
		t.Errorf("a delivery that carried the payload is relayed as any other: relays = %d, zoom = %d, want 1 and 3", policy.Relays(), policy.Zoom())
	}
}

// An enum variable holds a variant of its enum, is compared with `===` and `!==`
// to a variant or to another variable of the same enum, and takes a conditional
// of two variants. The scenario names a value as the enum document does, so the
// machine's own type is read back through its `String`.
func TestAnEnumVariableHoldsAVariantOfItsEnum(t *testing.T) {
	policy := static_enum.NewStaticEnumPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_enum", drive[static_enum.StaticEnumState, static_enum.StaticEnumEvent](&policy, map[string]func() any{
		"layout": func() any { return policy.Layout().String() },
		// `previous` is the machine's own, which the scenario states anyway.
		"previous": func() any {
			return static_enum.StaticEnumViewModeEnum(unexportedUint(&policy, "vPrevious")).String()
		},
		"changes": func() any { return policy.Changes() },
	}))
}

// docs/adr/0047: a value of an enum is read as the number its variant declares and
// a number back as the variant that declares it; a number no variant declares is
// error.execution, and the variable keeps what it held.
func TestAnEnumIsReadAsItsNumberAndBack(t *testing.T) {
	policy := static_enum_number.NewStaticEnumNumberPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_enum_number", drive[static_enum_number.StaticEnumNumberState, static_enum_number.StaticEnumNumberEvent](&policy, map[string]func() any{
		"number":   func() any { return policy.Number() },
		"status":   func() any { return policy.Status().String() },
		"checks":   func() any { return policy.Checks() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// docs/adr/0048: a condition, a transform, two lookups, an interpolation and a
// validator called as `Alias(args)`; a lookup whose miss is an error fails into
// error.execution, and the variable keeps what it held.
func TestTheKindsThatAreFunctionsAreCalledAsAnAlgorithmIs(t *testing.T) {
	policy := static_forge_calls.NewStaticForgeCallsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_forge_calls", drive[static_forge_calls.StaticForgeCallsState, static_forge_calls.StaticForgeCallsEvent](&policy, map[string]func() any{
		"gear":     func() any { return policy.Gear() },
		"ratio":    func() any { return policy.Ratio() },
		"code":     func() any { return policy.Code() },
		"misses":   func() any { return policy.Misses() },
		"level":    func() any { return policy.Level() },
		"offset":   func() any { return policy.Offset() },
		"accepted": func() any { return policy.Accepted() },
		"rpm":      func() any { return policy.Rpm() },
		"limit":    func() any { return policy.Limit() },
		"highs":    func() any { return policy.Highs() },
		// A value of an enum handed over and taken back, by the name its document
		// declares, and the text a validator is handed (docs/adr/0051).
		"phase":    func() any { return policy.Phase().String() },
		"weight":   func() any { return policy.Weight().String() },
		"customer": func() any { return policy.Customer() },
		"known":    func() any { return policy.Known() },
	}))
}

// A list is filled to its bound and emptied: an append to a full one appends
// nothing and raises error.execution, and what a host reads of a list is a copy.
func TestAListIsFilledToItsBoundAndEmptied(t *testing.T) {
	policy := static_list.NewStaticListPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_list", drive[static_list.StaticListState, static_list.StaticListEvent](&policy, map[string]func() any{
		"picked":   func() any { return policy.Picked() },
		"refusals": func() any { return policy.Refusals() },
		"count":    func() any { return policy.Count() },
	}))
}

// A list variable takes what an algorithm returns as a list, whole; a call that
// fails leaves the list as it was and raises error.execution.
func TestAListTakesWhatAnAlgorithmReturnsWhole(t *testing.T) {
	policy := static_list_assign.NewStaticListAssignPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_list_assign", drive[static_list_assign.StaticListAssignState, static_list_assign.StaticListAssignEvent](&policy, map[string]func() any{
		"shown":    func() any { return policy.Shown() },
		"few":      func() any { return policy.Few() },
		"first":    func() any { return policy.First() },
		"count":    func() any { return policy.Count() },
		"size":     func() any { return policy.Size() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A statechart hands the algorithms the records and lists it holds, and the
// event's own payload, and takes back what they return, written only when the
// call succeeded and held to the bound of the variable it is written to.
func TestAStatechartHandsItsStateToAnAlgorithmAndTakesItBack(t *testing.T) {
	policy := static_state_algorithm.NewStaticStateAlgorithmPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_state_algorithm", drive[static_state_algorithm.StaticStateAlgorithmState, static_state_algorithm.StaticStateAlgorithmEvent](&policy, map[string]func() any{
		"entries":  func() any { return entriesJSON(policy.Entries()) },
		"total":    func() any { return totalJSON(policy.Total()) },
		"last":     func() any { return entryJSON(policy.Last()) },
		"ids":      func() any { return policy.Ids() },
		"idsum":    func() any { return policy.Idsum() },
		"large":    func() any { return policy.Large() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A statechart hands the standard text algorithms the record and the list of
// records it holds, whose text is bounded, and takes back what they return: a
// text past the bound is refused where the payload is taken, the state as it was.
func TestAStatechartHandsBoundedTextToAnAlgorithmAndTakesItBack(t *testing.T) {
	policy := static_text_record.NewStaticTextRecordPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_text_record", drive[static_text_record.StaticTextRecordState, static_text_record.StaticTextRecordEvent](&policy, map[string]func() any{
		"slots":    func() any { return slotsJSON(policy.Slots()) },
		"held":     func() any { return slotJSON(policy.Held()) },
		"incoming": func() any { return slotJSON(policy.Incoming()) },
		"known":    func() any { return policy.Known() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A statechart hands the algorithms records whose field is a value of an enum, and
// a value of the enum itself, and takes back a list of those records and a value of
// the enum: each crosses by the name its variant is declared with, which is what a
// host reads it back as.
func TestAStatechartHandsAnEnumToAnAlgorithmAndTakesItBack(t *testing.T) {
	policy := static_state_algorithm_enum.NewStaticStateAlgorithmEnumPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_state_algorithm_enum", drive[static_state_algorithm_enum.StaticStateAlgorithmEnumState, static_state_algorithm_enum.StaticStateAlgorithmEnumEvent](&policy, map[string]func() any{
		"items": func() any {
			items := policy.Items()
			out := make([]any, len(items))
			for i, item := range items {
				out[i] = map[string]any{"id": item.Id(), "status": item.Status().String()}
			}
			return out
		},
		"last":         func() any { return policy.Last().String() },
		"openCount":    func() any { return policy.OpenCount() },
		"startedCount": func() any { return policy.StartedCount() },
		"doneCount":    func() any { return policy.DoneCount() },
		"checks":       func() any { return policy.Checks() },
		"refusals":     func() any { return policy.Refusals() },
	}))
}

// An element is read by its index like any number, and an index below zero or
// not below the length is a failure: nothing is read and error.execution says so.
func TestAListElementIsReadByItsIndex(t *testing.T) {
	policy := static_list_index.NewStaticListIndexPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_list_index", drive[static_list_index.StaticListIndexState, static_list_index.StaticListIndexEvent](&policy, map[string]func() any{
		"picked":   func() any { return policy.Picked() },
		"cursor":   func() any { return policy.Cursor() },
		"under":    func() any { return policy.Under() },
		"first":    func() any { return policy.First() },
		"last":     func() any { return policy.Last() },
		"ordered":  func() any { return policy.Ordered() },
		"room":     func() any { return policy.Room() },
		"count":    func() any { return policy.Count() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A `<foreach>` walks the list as it was when the loop began, binds its item and
// index, and an error in its body ends the block that holds it.
func TestAForeachWalksAListVariable(t *testing.T) {
	policy := static_foreach.NewStaticForeachPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_foreach", drive[static_foreach.StaticForeachState, static_foreach.StaticForeachEvent](&policy, map[string]func() any{
		"picked":    func() any { return policy.Picked() },
		"total":     func() any { return policy.Total() },
		"weighted":  func() any { return policy.Weighted() },
		"small":     func() any { return policy.Small() },
		"crossings": func() any { return policy.Crossings() },
		"visited":   func() any { return policy.Visited() },
		"finished":  func() any { return policy.Finished() },
		"errors":    func() any { return policy.Errors() },
	}))
}

// A 32-bit real is a native float32 field: every operation on it is rounded to
// binary32 where it is made. A host reads it as the float64 it widens to, which
// is exact, and that is the number the scenario states.
func TestARealIsANativeBinary32Field(t *testing.T) {
	policy := static_real32.NewStaticReal32Policy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_real32", drive[static_real32.StaticReal32State, static_real32.StaticReal32Event](&policy, map[string]func() any{
		"level": func() any { return float64(policy.Level()) },
		"drift": func() any { return float64(policy.Drift()) },
		"wide":  func() any { return policy.Wide() },
		"total": func() any { return float64(policy.Total()) },
		"samples": func() any {
			// A list of float32 is read element by element as the float64 each
			// widens to: JSON would print the float32 itself, `0.3`.
			widened := make([]float64, 0, len(policy.Samples()))
			for _, v := range policy.Samples() {
				widened = append(widened, float64(v))
			}
			return widened
		},
	}))
}

// A 64-bit real is a native float64 field: a product and a sum, a quotient, a
// guard comparing it with a literal, and a `<foreach>` summing a list of reals.
func TestARealIsANativeBinary64Field(t *testing.T) {
	policy := static_real.NewStaticRealPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_real", drive[static_real.StaticRealState, static_real.StaticRealEvent](&policy, map[string]func() any{
		"level":   func() any { return policy.Level() },
		"total":   func() any { return policy.Total() },
		"drift":   func() any { return policy.Drift() },
		"samples": func() any { return policy.Samples() },
		"errors":  func() any { return policy.Errors() },
	}))
}

func TestAnAppendThatFailsEndsItsBlock(t *testing.T) {
	policy := static_block_ends_list.NewStaticBlockEndsListPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_block_ends_list", drive[static_block_ends_list.StaticBlockEndsListState, static_block_ends_list.StaticBlockEndsListEvent](&policy, map[string]func() any{
		"picked":      func() any { return policy.Picked() },
		"afterAppend": func() any { return policy.AfterAppend() },
		"errors":      func() any { return policy.Errors() },
	}))
}

// A record variable is built whole from its `<sce:set>`s, read field by field,
// and updated a field at a time — from the machine's own value and from a typed
// event payload. A field assignment that does not fit is skipped, and the one
// after it in the same block is not processed.
func TestARecordIsBuiltWholeAndUpdatedAFieldAtATime(t *testing.T) {
	policy := static_record_fields.NewStaticRecordFieldsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_fields", drive[static_record_fields.StaticRecordFieldsState, static_record_fields.StaticRecordFieldsEvent](&policy, map[string]func() any{
		"shown":    func() any { return dayJSON(policy.Shown()) },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A list of records is filled by name from a record variable or a loop's item,
// walked by a `<foreach>`, and a record is taken whole.
func TestAListHoldsRecordsAndAForeachWalksThem(t *testing.T) {
	policy := static_record_list.NewStaticRecordListPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_list", drive[static_record_list.StaticRecordListState, static_record_list.StaticRecordListEvent](&policy, map[string]func() any{
		"days":   func() any { return daysJSON(policy.Days()) },
		"copies": func() any { return daysJSON(policy.Copies()) },
		"draft":  func() any { return dayJSON(policy.Draft()) },
		"last":   func() any { return dayJSON(policy.Last()) },
		"total":  func() any { return policy.Total() },
		"errors": func() any { return policy.Errors() },
	}))
}

// A field of the element a list of records is indexed at is read like any
// number, and an index outside the list is a failure.
func TestAFieldOfAnIndexedRecordIsRead(t *testing.T) {
	policy := static_record_list_index.NewStaticRecordListIndexPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_list_index", drive[static_record_list_index.StaticRecordListIndexState, static_record_list_index.StaticRecordListIndexEvent](&policy, map[string]func() any{
		"cursor":   func() any { return policy.Cursor() },
		"day":      func() any { return policy.Day() },
		"year":     func() any { return policy.Year() },
		"sum":      func() any { return policy.Sum() },
		"ordered":  func() any { return policy.Ordered() },
		"refusals": func() any { return policy.Refusals() },
		"picked":   func() any { return dayJSON(policy.Picked()) },
	}))
}

// A record with a 64-bit real field is built whole, written a field at a time,
// and replaced from a typed payload without losing a bit of the real it carried.
func TestARecordHoldsARealFieldToTheBit(t *testing.T) {
	policy := static_record_real.NewStaticRecordRealPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_real", drive[static_record_real.StaticRecordRealState, static_record_real.StaticRecordRealEvent](&policy, map[string]func() any{
		"last": func() any { return readingJSON(policy.Last()) },
		"sum":  func() any { return policy.Sum() },
	}))
}

// A record with a 32-bit real field is built whole, written a field at a time,
// and replaced from a typed payload: the double the payload carried lands as the
// single nearest it.
func TestARecordHoldsASingleFieldAsTheSingleNearestThePayload(t *testing.T) {
	policy := static_record_real32.NewStaticRecordReal32Policy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_real32", drive[static_record_real32.StaticRecordReal32State, static_record_real32.StaticRecordReal32Event](&policy, map[string]func() any{
		"last":   func() any { return reading32JSON(policy.Last()) },
		"sum":    func() any { return float64(policy.Sum()) },
		"errors": func() any { return policy.Errors() },
	}))
}

// A record's bytes field is held to the bytes its schema declares: an assignment
// past the bound — from a literal or a bytes variable — writes nothing, raises
// error.execution and ends its block, and a list of such records holds copies with
// their bytes. A scenario writes a byte string in hexadecimal, read into the
// byte-exact Latin-1 text the wire spells it as (scenario_bytes_test.go).
func TestARecordHoldsABytesFieldWithinTheBoundItsSchemaDeclares(t *testing.T) {
	policy := static_record_bytes.NewStaticRecordBytesPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_bytes", drive[static_record_bytes.StaticRecordBytesState, static_record_bytes.StaticRecordBytesEvent](&policy, map[string]func() any{
		"last":    func() any { return framedJSON(policy.Last()) },
		"spare":   func() any { return sce.BytesAsPayloadText(policy.Spare()) },
		"frames":  func() any { return framedsJSON(policy.Frames()) },
		"size":    func() any { return policy.Size() },
		"matches": func() any { return policy.Matches() },
		"misses":  func() any { return policy.Misses() },
		"leads":   func() any { return policy.Leads() },
		"errors":  func() any { return policy.Errors() },
	}))
}

// A host that writes into the bytes of a record it was handed changes nothing of the
// machine: the reader the record gives the field answers a copy, and so does the
// reader of a list of records, whose records hold the machine's own slices.
func TestAHostThatWritesIntoARecordsBytesItWasHandedChangesNothingOfTheMachine(t *testing.T) {
	policy := static_record_bytes.NewStaticRecordBytesPolicy()
	policy.SessionID = sce.GenerateSessionID()
	handed := policy.Last().Frame()
	handed[0] = 'z'
	if got := sce.BytesAsPayloadText(policy.Last().Frame()); got != "ab" {
		t.Fatalf("the record holds %q after a host wrote into its copy, want %q", got, "ab")
	}
}

// The bytes an event's payload carries are read into a bytes variable, into a
// record's field and into a whole record, each held to its own bound: a value past it
// writes nothing, raises error.execution and ends its block. The wire spells a byte
// string as its byte-exact Latin-1 text, which a scenario's hexadecimal is read into.
func TestThePayloadOfAnEventCarriesBytesHeldWithinTheirBounds(t *testing.T) {
	policy := static_payload_bytes.NewStaticPayloadBytesPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_payload_bytes", drive[static_payload_bytes.StaticPayloadBytesState, static_payload_bytes.StaticPayloadBytesEvent](&policy, map[string]func() any{
		"last":    func() any { return framedJSON(policy.Last()) },
		"held":    func() any { return sce.BytesAsPayloadText(policy.Held()) },
		"frames":  func() any { return framedsJSON(policy.Frames()) },
		"size":    func() any { return policy.Size() },
		"matches": func() any { return policy.Matches() },
		"misses":  func() any { return policy.Misses() },
		"errors":  func() any { return policy.Errors() },
	}))
}

// A composed payload is read at depths 1 to 3, and a delivery outside its type at any
// depth is refused whole, before any transition is selected, error.execution raised
// once (docs/adr/0086, sections 4.2, 6 and 14.2).
func TestAComposedPayloadIsReadAtAnyDepthAndRefusedWholeOutsideItsType(t *testing.T) {
	policy := static_composed_payload.NewStaticComposedPayloadPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_composed_payload", drive[static_composed_payload.StaticComposedPayloadState, static_composed_payload.StaticComposedPayloadEvent](&policy, map[string]func() any{
		"item_count":  func() any { return policy.ItemCount() },
		"tag_count":   func() any { return policy.TagCount() },
		"word_count":  func() any { return policy.WordCount() },
		"id_sum":      func() any { return policy.IdSum() },
		"cell_sum":    func() any { return policy.CellSum() },
		"cell":        func() any { return policy.Cell() },
		"first_tags":  func() any { return policy.FirstTags() },
		"first_maybe": func() any { return optionalJSON(policy.FirstMaybe()) },
		"late":        func() any { return policy.Late() },
		"refusals":    func() any { return policy.Refusals() },
	}))
}

// A list of a payload that may be absent is measured, indexed and walked where a test
// proves it present, a loop inside a loop over it included: a list of numbers, of
// texts and of records, and one each element of a list holds. An absent list and an
// empty one are two values, and one past its bound is refused whole (docs/adr/0055,
// section 3; docs/adr/0086, section 6).
func TestAListThatMayBeAbsentIsWalkedWhereItIsProvenPresent(t *testing.T) {
	policy := static_optional_list_payload.NewStaticOptionalListPayloadPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_optional_list_payload", drive[static_optional_list_payload.StaticOptionalListPayloadState, static_optional_list_payload.StaticOptionalListPayloadEvent](&policy, map[string]func() any{
		"absent":        func() any { return policy.Absent() },
		"spare_len":     func() any { return policy.SpareLen() },
		"spare_first":   func() any { return policy.SpareFirst() },
		"spare_sum":     func() any { return policy.SpareSum() },
		"spare_indexed": func() any { return policy.SpareIndexed() },
		"spare_pairs":   func() any { return policy.SparePairs() },
		"nameless":      func() any { return policy.Nameless() },
		"name_count":    func() any { return policy.NameCount() },
		"name_bytes":    func() any { return policy.NameBytes() },
		"first_name":    func() any { return policy.FirstName() },
		"last_name":     func() any { return policy.LastName() },
		"untagged":      func() any { return policy.Untagged() },
		"tag_count":     func() any { return policy.TagCount() },
		"tag_bytes":     func() any { return policy.TagBytes() },
		"extra_count":   func() any { return policy.ExtraCount() },
		"extra_first":   func() any { return policy.ExtraFirst() },
		"extra_ids":     func() any { return policy.ExtraIds() },
		"extra_tags":    func() any { return policy.ExtraTags() },
		"refusals":      func() any { return policy.Refusals() },
	}))
}

// A <content expr> that names a record carries it whole as the event's data, a
// composed field included: a payload relayed by `_event.data` comes back as it was
// sent, and a record variable that holds a list is read back field by field
// (docs/adr/0086, section 5.2, as amended 2026-12-03).
func TestAContentRecordIsCarriedWholeAsTheEventsData(t *testing.T) {
	policy := static_composed_content.NewStaticComposedContentPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_composed_content", drive[static_composed_content.StaticComposedContentState, static_composed_content.StaticComposedContentEvent](&policy, map[string]func() any{
		"deliveries":  func() any { return policy.Deliveries() },
		"item_count":  func() any { return policy.ItemCount() },
		"tag_count":   func() any { return policy.TagCount() },
		"id_sum":      func() any { return policy.IdSum() },
		"cell_sum":    func() any { return policy.CellSum() },
		"level_count": func() any { return policy.LevelCount() },
		"late_sum":    func() any { return policy.LateSum() },
		"refusals":    func() any { return policy.Refusals() },
		"row_id":      func() any { return policy.RowId() },
		"tag_len":     func() any { return policy.TagLen() },
	}))
}

// A payload whose records and enum the statechart does not import is relayed
// whole by _event.data: they are known through the imports of the schema that
// holds them, and what comes back is what was sent (docs/adr/0086, section 1.8,
// as amended 2026-12-03).
func TestARecordASchemaImportsIsRelayedWithoutAnImportOfItsOwn(t *testing.T) {
	policy := static_composed_relay.NewStaticComposedRelayPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_composed_relay", drive[static_composed_relay.StaticComposedRelayState, static_composed_relay.StaticComposedRelayEvent](&policy, map[string]func() any{
		"deliveries":  func() any { return policy.Deliveries() },
		"item_count":  func() any { return policy.ItemCount() },
		"tag_count":   func() any { return policy.TagCount() },
		"id_sum":      func() any { return policy.IdSum() },
		"level_count": func() any { return policy.LevelCount() },
		"refusals":    func() any { return policy.Refusals() },
	}))
}

// A host that raised an event with a slice of its own and then wrote into it changes
// nothing of the machine: the variable, the record's field and the whole record each
// hold a copy of the bytes the machine read, so the bound it judged still describes
// what it holds.
func TestAHostThatWritesIntoTheBytesItRaisedAnEventWithChangesNothingOfTheMachine(t *testing.T) {
	policy := static_payload_bytes.NewStaticPayloadBytesPolicy()
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_payload_bytes.StaticPayloadBytesState, static_payload_bytes.StaticPayloadBytesEvent](&policy)
	engine.SetClock(sce.NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	toVariable := []byte("wxyz")
	static_payload_bytes.StaticPayloadBytesRaiseFramedTaken(engine, 100, toVariable)
	engine.Step()
	toVariable[0] = 'X'
	if got := sce.BytesAsPayloadText(policy.Held()); got != "wxyz" {
		t.Fatalf("the variable holds %q after a host wrote into the slice it raised the event with, want %q", got, "wxyz")
	}

	toField := []byte("abcd")
	static_payload_bytes.StaticPayloadBytesRaiseFramedTaken(engine, 7, toField)
	engine.Step()
	toField[0] = 'X'
	if got := sce.BytesAsPayloadText(policy.Last().Frame()); got != "abcd" {
		t.Fatalf("the record's field holds %q after the same write, want %q", got, "abcd")
	}

	whole := []byte("whole")
	static_payload_bytes.StaticPayloadBytesRaiseFramedTaken(engine, 200, whole)
	engine.Step()
	whole[0] = 'X'
	if got := sce.BytesAsPayloadText(policy.Last().Frame()); got != "whole" {
		t.Fatalf("the record taken whole holds %q after the same write, want %q", got, "whole")
	}
	if got := sce.BytesAsPayloadText(policy.Frames()[0].Frame()); got != "whole" {
		t.Fatalf("the list holds %q after the same write, want %q", got, "whole")
	}
}

// A record's string field is held to the UTF-8 bytes its schema declares: an
// assignment past the bound — from a literal, a string variable or a payload —
// writes nothing, raises error.execution and ends its block, and a list of such
// records holds copies with their text.
func TestARecordHoldsAStringFieldWithinTheBoundItsSchemaDeclares(t *testing.T) {
	policy := static_record_string.NewStaticRecordStringPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_string", drive[static_record_string.StaticRecordStringState, static_record_string.StaticRecordStringEvent](&policy, map[string]func() any{
		"last":   func() any { return labelledJSON(policy.Last()) },
		"note":   func() any { return policy.Note() },
		"labels": func() any { return labelledsJSON(policy.Labels()) },
		"errors": func() any { return policy.Errors() },
	}))
}

// A text template rendered into a string variable (docs/adr/0087, section 3.1):
// the same text on every lane, an untrusted text fenced with every marker
// removed, and a hole that fails writing nothing.
func TestARenderPutsEachHoleIntoTheVariableThatHoldsTheText(t *testing.T) {
	policy := static_render.NewStaticRenderPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_render", drive[static_render.StaticRenderState, static_render.StaticRenderEvent](&policy, map[string]func() any{
		"note":     func() any { return policy.Note() },
		"count":    func() any { return policy.Count() },
		"said":     func() any { return policy.Said() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A record may hold an enum: its field is read back by the name the enum
// document declares.
func TestARecordHoldsAnEnumField(t *testing.T) {
	policy := static_record_enum.NewStaticRecordEnumPolicy()
	policy.SessionID = sce.GenerateSessionID()
	viewJSON := func(view static_record_enum.StaticRecordEnumViewRecord) any {
		return map[string]any{"layout": view.Layout().String(), "zoom": view.Zoom()}
	}
	replay(t, "static_record_enum", drive[static_record_enum.StaticRecordEnumState, static_record_enum.StaticRecordEnumEvent](&policy, map[string]func() any{
		"shown": func() any { return viewJSON(policy.Shown()) },
		"seen": func() any {
			seen := policy.Seen()
			out := make([]any, len(seen))
			for i, view := range seen {
				out[i] = viewJSON(view)
			}
			return out
		},
		"weeks": func() any { return policy.Weeks() },
		"flips": func() any { return policy.Flips() },
		"leads": func() any { return policy.Leads() },
	}))
}

// optionalJSON is an optional value as a scenario states it (docs/adr/0055):
// `null` where it is absent, and its value where it is present.
func optionalJSON[T any](value optional.Of[T]) any {
	if v, ok := value.Get(); ok {
		return v
	}
	return nil
}

// optionalNameJSON is an optional value of an enum as a scenario states it:
// `null`, or the name the enum document declares for the value.
func optionalNameJSON[T fmt.Stringer](value optional.Of[T]) any {
	if v, ok := value.Get(); ok {
		return v.String()
	}
	return nil
}

// A value that may be absent (docs/adr/0055) is held in a variable, a record's
// field and a list of records, carried by a payload, a send and the done data
// as `null` or a value, read only where a test proves it present, compared
// totally, and read with a default that is evaluated only where it is absent.
func TestAValueThatMayBeAbsentIsHeldTestedAndRead(t *testing.T) {
	policy := static_optional.NewStaticOptionalPolicy()
	policy.SessionID = sce.GenerateSessionID()
	dueJSON := func(item static_optional.StaticOptionalDueRecord) any {
		// A record's 64-bit field is the text of its digits, as every other
		// record a scenario states holds one.
		var due any
		if v, ok := item.Due().Get(); ok {
			due = signedDigits(v)
		}
		return map[string]any{
			"id":     item.Id(),
			"due":    due,
			"title":  optionalJSON(item.Title()),
			"status": optionalNameJSON(item.Status()),
		}
	}
	replay(t, "static_optional", drive[static_optional.StaticOptionalState, static_optional.StaticOptionalEvent](&policy, map[string]func() any{
		"due":    func() any { return optionalJSON(policy.Due()) },
		"other":  func() any { return optionalJSON(policy.Other()) },
		"title":  func() any { return optionalJSON(policy.Title()) },
		"status": func() any { return optionalNameJSON(policy.Status()) },
		"item":   func() any { return dueJSON(policy.Item()) },
		"items": func() any {
			items := policy.Items()
			out := make([]any, len(items))
			for i, item := range items {
				out[i] = dueJSON(item)
			}
			return out
		},
		"days":       func() any { return policy.Days() },
		"following":  func() any { return policy.Following() },
		"late":       func() any { return policy.Late() },
		"early":      func() any { return policy.Early() },
		"label":      func() any { return policy.Label() },
		"plain":      func() any { return policy.Plain().String() },
		"kept":       func() any { return policy.Kept() },
		"listed":     func() any { return policy.Listed() },
		"missing":    func() any { return policy.Missing() },
		"same":       func() any { return policy.Same() },
		"absent":     func() any { return policy.Absent() },
		"statusDone": func() any { return policy.StatusDone() },
		"echoed":     func() any { return policy.Echoed() },
		"echoTitle":  func() any { return optionalJSON(policy.EchoTitle()) },
		"echoStatus": func() any { return optionalNameJSON(policy.EchoStatus()) },
		"fallbacks":  func() any { return policy.Fallbacks() },
		"errors":     func() any { return policy.Errors() },
	}))
}

// A statechart hands algorithms values that may be absent and holds the ones they
// give back (docs/adr/0055): a list of records whose day may be absent, ordered,
// filtered and summed, and an optional day handed in and taken back, `null` among
// them.
func TestAStatechartHandsAnAlgorithmAValueThatMayBeAbsent(t *testing.T) {
	policy := static_state_algorithm_optional.NewStaticStateAlgorithmOptionalPolicy()
	policy.SessionID = sce.GenerateSessionID()
	goalJSON := func(goal static_state_algorithm_optional.StaticStateAlgorithmOptionalGoalRecord) any {
		// A record's 64-bit field is the text of its digits.
		var day any
		if v, ok := goal.Day().Get(); ok {
			day = signedDigits(v)
		}
		return map[string]any{"id": goal.Id(), "day": day, "weight": goal.Weight()}
	}
	replay(t, "static_state_algorithm_optional", drive[static_state_algorithm_optional.StaticStateAlgorithmOptionalState, static_state_algorithm_optional.StaticStateAlgorithmOptionalEvent](&policy, map[string]func() any{
		"goals": func() any {
			goals := policy.Goals()
			out := make([]any, len(goals))
			for i, goal := range goals {
				out[i] = goalJSON(goal)
			}
			return out
		},
		"first":   func() any { return optionalJSON(policy.First()) },
		"left":    func() any { return optionalJSON(policy.Left()) },
		"undated": func() any { return policy.Undated() },
		"total":   func() any { return policy.Total() },
		"errors":  func() any { return policy.Errors() },
	}))
}

// A log replayed through a revision that widened a field (docs/adr/0055,
// section 6): an entry written when the day was an int64 reads it present, one
// written after carries `null` for an absent day, a reminder the later revision
// added with no default reads absent where an entry lacks it, and an entry that
// lacks the day, a field of the first revision, is refused.
func TestAnOlderEntryReadsAWidenedFieldPresentAndANewerNullAbsent(t *testing.T) {
	policy := static_optional_widened.NewStaticOptionalWidenedPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_optional_widened", drive[static_optional_widened.StaticOptionalWidenedState, static_optional_widened.StaticOptionalWidenedEvent](&policy, map[string]func() any{
		"entry":    func() any { return policy.Entry() },
		"due":      func() any { return optionalJSON(policy.Due()) },
		"remind":   func() any { return optionalJSON(policy.Remind()) },
		"taken":    func() any { return policy.Taken() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// itemPickRecord is a `record:Item` (schema_item_pick) as a host reads it: an id,
// a text of at most sixteen UTF-8 bytes and a count.
type itemPickRecord interface {
	Id() uint32
	Title() string
	Count() int32
}

// itemPickJSON is an item as a scenario states it: its fields by the schema's ids.
func itemPickJSON(item itemPickRecord) any {
	return map[string]any{"id": item.Id(), "title": item.Title(), "count": item.Count()}
}

// optionalItemPickJSON is an optional record as a scenario states it (docs/adr/0055,
// step 9): `null` where it is absent, and the record's fields where it is present.
func optionalItemPickJSON[R itemPickRecord](item optional.Of[R]) any {
	if present, ok := item.Get(); ok {
		return itemPickJSON(present)
	}
	return nil
}

// A record that may be absent (docs/adr/0055, step 9) starts absent, is taken
// whole from a payload, a record variable, a list's element and an algorithm's
// answer, is read as `pick.value.f` and written the same way only where a test
// proves it present, and is made absent again by `null`.
func TestARecordThatMayBeAbsentIsHeldReadAndWrittenWhereProven(t *testing.T) {
	policy := static_optional_record.NewStaticOptionalRecordPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_optional_record", drive[static_optional_record.StaticOptionalRecordState, static_optional_record.StaticOptionalRecordEvent](&policy, map[string]func() any{
		"pick":  func() any { return optionalItemPickJSON(policy.Pick()) },
		"found": func() any { return optionalItemPickJSON(policy.Found()) },
		"draft": func() any { return itemPickJSON(policy.Draft()) },
		"items": func() any {
			items := policy.Items()
			out := make([]any, len(items))
			for i, item := range items {
				out[i] = itemPickJSON(item)
			}
			return out
		},
		"title":  func() any { return policy.Title() },
		"count":  func() any { return policy.Count() },
		"shown":  func() any { return policy.Shown() },
		"known":  func() any { return policy.Known() },
		"absent": func() any { return policy.Absent() },
		"errors": func() any { return policy.Errors() },
	}))
}

// A 64-bit integer crosses a `<send>`'s `<param>` as the text of its digits and is
// read back from it: the low digits of a value past 2^53 are the ones that were
// sent, and a number past 2^53 - 1 is refused where it is read.
func TestA64BitIntegerCrossesAsItsDigits(t *testing.T) {
	policy := static_wire_wide.NewStaticWireWidePolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_wire_wide", drive[static_wire_wide.StaticWireWideState, static_wire_wide.StaticWireWideEvent](&policy, map[string]func() any{
		"low":      func() any { return policy.Low() },
		"smallLow": func() any { return policy.SmallLow() },
		"large":    func() any { return policy.Large() },
		"negative": func() any { return policy.Negative() },
		"relays":   func() any { return policy.Relays() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// The payload of an event is a record of its schema taken whole: it replaces a
// record variable in one assignment and is appended whole to a list, the enum
// field read back by the name the enum document declares.
func TestThePayloadOfAnEventIsTakenWholeAsARecord(t *testing.T) {
	policy := static_whole_payload.NewStaticWholePayloadPolicy()
	policy.SessionID = sce.GenerateSessionID()
	viewJSON := func(view static_whole_payload.StaticWholePayloadViewRecord) any {
		return map[string]any{"layout": view.Layout().String(), "zoom": view.Zoom()}
	}
	replay(t, "static_whole_payload", drive[static_whole_payload.StaticWholePayloadState, static_whole_payload.StaticWholePayloadEvent](&policy, map[string]func() any{
		"shown": func() any { return viewJSON(policy.Shown()) },
		"seen": func() any {
			seen := policy.Seen()
			out := make([]any, len(seen))
			for i, view := range seen {
				out[i] = viewJSON(view)
			}
			return out
		},
		"updates": func() any { return policy.Updates() },
		"agendas": func() any { return policy.Agendas() },
		"others":  func() any { return policy.Others() },
	}))
}

// A text read into a record of a schema, or its refusal kept as a record of the
// standard refusal document, the same code, pointer and bound on every lane
// (docs/adr/0087, section 9.1).
func TestALiftReadsATextIntoARecordOrKeepsItsRefusal(t *testing.T) {
	policy := static_lift.NewStaticLiftPolicy()
	policy.SessionID = sce.GenerateSessionID()
	answerJSON := func(a static_lift.StaticLiftAnswerRecord) any {
		return map[string]any{
			"id": a.Id(), "amount": signedDigits(a.Amount()), "title": a.Title(), "kind": a.Kind().String(),
			"note": a.Note(), "tag": sce.BytesAsPayloadText(a.Tag()), "priority": a.Priority(),
		}
	}
	replay(t, "static_lift", drive[static_lift.StaticLiftState, static_lift.StaticLiftEvent](&policy, map[string]func() any{
		"answer": func() any {
			if answer, ok := policy.Answer().Get(); ok {
				return answerJSON(answer)
			}
			return nil
		},
		"why": func() any {
			if why, ok := policy.Why().Get(); ok {
				return map[string]any{"code": why.Code().String(), "path": why.Path(), "bound": why.Bound(), "offset": why.Offset()}
			}
			return nil
		},
		"said":   func() any { return policy.Said() },
		"lifts":  func() any { return policy.Lifts() },
		"errors": func() any { return policy.Errors() },
	}))
}

// savedVariable is the variable `id` of `saved`, a state the machine was just
// saved as (`err` what saving it answered), as the JSON a scenario states: the
// variable's saved form, which is the one spelling of a composed value every lane
// shares.
func savedVariable(t *testing.T, saved *sce.SavedState, err error, id string) any {
	t.Helper()
	if err != nil {
		t.Fatalf("the machine saves: %v", err)
	}
	value, err := saved.Variable(id)
	if err != nil {
		t.Fatalf("the saved state holds `%s`: %v", id, err)
	}
	var read any
	if err := json.Unmarshal([]byte(sce.WriteJSON(value)), &read); err != nil {
		t.Fatalf("the saved `%s` is no JSON: %v", id, err)
	}
	return read
}

// A record whose schema holds a list is filled from a typed payload a field at a
// time, the list among them, each written through the record the machine holds.
// The record is the machine's own struct, which no host reader answers, so each
// variable is read from the saved state: the record is written by its type there.
func TestARecordWhoseSchemaHoldsAListIsFilledAFieldAtATime(t *testing.T) {
	type state = static_record_list_fields.StaticRecordListFieldsState
	type event = static_record_list_fields.StaticRecordListFieldsEvent
	policy := static_record_list_fields.NewStaticRecordListFieldsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[state, event](&policy)
	engine.SetClock(sce.NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}
	variables := map[string]func() any{}
	for _, id := range []string{"last", "weighed"} {
		variables[id] = func() any {
			saved, err := static_record_list_fields.StaticRecordListFieldsSaveAt(engine, savedAtMs)
			return savedVariable(t, saved, err, id)
		}
	}
	replay(t, "static_record_list_fields", machine{
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settleComposed(&policy, engine.Step, engine.Tick)
		},
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		advance: engine.AdvanceTimeUs,
		state: func() string {
			var atomic []string
			for _, active := range engine.GetActiveStates() {
				if !policy.IsCompoundState(active) {
					atomic = append(atomic, active.String())
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0]
		},
		configuration: func() []string {
			var ids []string
			for _, active := range engine.GetActiveStates() {
				ids = append(ids, active.String())
			}
			return ids
		},
		ended:     func() bool { return engine.IsInFinalState() },
		donedata:  func() string { return engine.DonedataAtFinal() },
		variables: variables,
	})
}

// A record's field takes a list whole from a call of an algorithm and from a list
// variable, and keeps what it held where the call fails (docs/adr/0223, D1 to D3).
// The record is the machine's own struct, which no host reader answers, so each
// variable is read from the saved state: the record is written by its type there.
func TestARecordsFieldTakesAListWhole(t *testing.T) {
	type state = static_whole_field.StaticWholeFieldState
	type event = static_whole_field.StaticWholeFieldEvent
	policy := static_whole_field.NewStaticWholeFieldPolicy()
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[state, event](&policy)
	engine.SetClock(sce.NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}
	variables := map[string]func() any{}
	for _, id := range []string{"grant", "kept", "errors"} {
		variables[id] = func() any {
			saved, err := static_whole_field.StaticWholeFieldSaveAt(engine, savedAtMs)
			return savedVariable(t, saved, err, id)
		}
	}
	replay(t, "static_whole_field", machine{
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settleComposed(&policy, engine.Step, engine.Tick)
		},
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		advance: engine.AdvanceTimeUs,
		state: func() string {
			var atomic []string
			for _, active := range engine.GetActiveStates() {
				if !policy.IsCompoundState(active) {
					atomic = append(atomic, active.String())
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0]
		},
		configuration: func() []string {
			var ids []string
			for _, active := range engine.GetActiveStates() {
				ids = append(ids, active.String())
			}
			return ids
		},
		ended:     func() bool { return engine.IsInFinalState() },
		donedata:  func() string { return engine.DonedataAtFinal() },
		variables: variables,
	})
}

// A text read into a record that holds a list of records, or its refusal kept, at
// every depth of the record: the list's counts, a field of an item, and a container
// opened past the deepest the record holds (docs/adr/0087, "Landing order" item 8).
// The machine's record is its own struct, which no host reader answers, so each
// variable is read from the saved state: the record is written by its type too.
func TestALiftReadsATextIntoARecordThatHoldsAList(t *testing.T) {
	type state = static_lift_list.StaticLiftListState
	type event = static_lift_list.StaticLiftListEvent
	policy := static_lift_list.NewStaticLiftListPolicy()
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[state, event](&policy)
	engine.SetClock(sce.NewManualClock(0))
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}
	variables := map[string]func() any{}
	for _, id := range []string{"answer", "why", "lifts", "errors", "priority", "held_items", "weeks", "other_reads"} {
		variables[id] = func() any {
			saved, err := static_lift_list.StaticLiftListSaveAt(engine, savedAtMs)
			return savedVariable(t, saved, err, id)
		}
	}
	replay(t, "static_lift_list", machine{
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settleComposed(&policy, engine.Step, engine.Tick)
		},
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		advance: engine.AdvanceTimeUs,
		state: func() string {
			var atomic []string
			for _, active := range engine.GetActiveStates() {
				if !policy.IsCompoundState(active) {
					atomic = append(atomic, active.String())
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0]
		},
		configuration: func() []string {
			var ids []string
			for _, active := range engine.GetActiveStates() {
				ids = append(ids, active.String())
			}
			return ids
		},
		ended:     func() bool { return engine.IsInFinalState() },
		donedata:  func() string { return engine.DonedataAtFinal() },
		variables: variables,
	})
}

// staticUnion drives the machine that holds a union (docs/adr/0092), reading
// each variable back as a saved state holds it: a union as its tag beside the
// fields of its case, and every other value as its type's saved form, which is
// the JSON a scenario states. A union is the machine's own value struct, which a
// host reads through its tag and its proven case, so its saved form is the one
// spelling of it every lane shares. A step that says `restore` saves the machine,
// discards it and restores it from the text, every union read back by its tag
// (section 6.1 item 7).
func staticUnion(t *testing.T) machine {
	t.Helper()
	type state = static_union.StaticUnionState
	type event = static_union.StaticUnionEvent
	start := func() (*static_union.StaticUnionPolicy, *sce.Engine[state, event]) {
		policy := static_union.NewStaticUnionPolicy()
		policy.SessionID = sce.GenerateSessionID()
		engine := sce.NewEngine[state, event](&policy)
		engine.SetClock(sce.NewManualClock(0))
		if err := engine.Initialize(); err != nil {
			t.Fatal(err)
		}
		return &policy, engine
	}
	policy, engine := start()
	variables := map[string]func() any{}
	for _, id := range []string{
		"built", "kept", "last_kind", "lifted", "lift_why", "refusals", "dots", "labels", "points",
		"radius", "width", "height", "many_shapes", "many_width", "many_radius", "maybe_width",
		"picked", "picked_maybe", "picks", "picked_width", "held", "held_why", "held_width",
		"board", "board_why", "board_shapes", "boards",
	} {
		variables[id] = func() any {
			saved, err := static_union.StaticUnionSaveAt(engine, savedAtMs)
			return savedVariable(t, saved, err, id)
		}
	}
	return machine{
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settleComposed(policy, engine.Step, engine.Tick)
		},
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		advance: engine.AdvanceTimeUs,
		state: func() string {
			var atomic []string
			for _, active := range engine.GetActiveStates() {
				if !policy.IsCompoundState(active) {
					atomic = append(atomic, active.String())
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0]
		},
		configuration: func() []string {
			var ids []string
			for _, active := range engine.GetActiveStates() {
				ids = append(ids, active.String())
			}
			return ids
		},
		ended:     func() bool { return engine.IsInFinalState() },
		donedata:  func() string { return engine.DonedataAtFinal() },
		variables: variables,
		restore: func() {
			saved, err := static_union.StaticUnionSaveAt(engine, savedAtMs)
			if err != nil {
				t.Fatalf("the machine saves: %v", err)
			}
			// Through its text, as a state that crossed a process boundary would.
			again, err := sce.SavedStateFromJSON(saved.ToJSON())
			if err != nil {
				t.Fatalf("the saved text reads: %v", err)
			}
			next := static_union.NewStaticUnionPolicy()
			restored, err := static_union.StaticUnionRestoreAt(&next, again, sce.NewManualClock(0), savedAtMs)
			if err != nil {
				t.Fatalf("the machine restores: %v", err)
			}
			policy, engine = &next, restored
		},
	}
}

// A payload that holds a union, read by testing its tag at the top, in a list and
// where it may be absent; a union variable built where it is declared and written
// where its case is proven, one that may be absent taking a union whole, and a
// text lifted into a union or its refusal kept (docs/adr/0092, sections 4 and 6.1).
func TestAUnionPayloadIsReadByItsTagAndEveryUnionRestores(t *testing.T) {
	replay(t, "static_union", staticUnion(t))
}

// A delivery written against an earlier revision of a schema that grew lacks
// the fields a later revision added, and takes their defaults; a delivery that
// lacks a field of the first revision is refused, and a field the schema does
// not name is not read.
func TestADeliveryOfAnEarlierRevisionTakesTheDefaultsOfTheFieldsAddedSince(t *testing.T) {
	policy := static_schema_revision.NewStaticSchemaRevisionPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_schema_revision", drive[static_schema_revision.StaticSchemaRevisionState, static_schema_revision.StaticSchemaRevisionEvent](&policy, map[string]func() any{
		"last": func() any {
			last := policy.Last()
			return map[string]any{"level": last.Level(), "layout": last.Layout().String(), "urgent": last.Urgent()}
		},
		"taken":    func() any { return policy.Taken() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// An enum value as a <param> crosses as the name its enum declares for it: a
// variable, a field of a record variable and a conditional, sent and read back
// through the schema.
func TestAnEnumValueCrossesAsTheNameItsEnumDeclares(t *testing.T) {
	policy := static_wire_enum.NewStaticWireEnumPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_wire_enum", drive[static_wire_enum.StaticWireEnumState, static_wire_enum.StaticWireEnumEvent](&policy, map[string]func() any{
		"layout": func() any { return policy.Layout().String() },
		"shown": func() any {
			shown := policy.Shown()
			return map[string]any{"layout": shown.Layout().String(), "zoom": shown.Zoom()}
		},
		"received":   func() any { return policy.Received().String() },
		"deliveries": func() any { return policy.Deliveries() },
	}))
}

// A byte string crosses a <param> and a <donedata> as its byte-exact Latin-1 text:
// sent to itself and read back through the typed payload, and carried by the done
// event's data.
func TestAByteStringCrossesAParamAsItsLatin1Text(t *testing.T) {
	policy := static_bytes_wire.NewStaticBytesWirePolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_bytes_wire", drive[static_bytes_wire.StaticBytesWireState, static_bytes_wire.StaticBytesWireEvent](&policy, map[string]func() any{
		"held":   func() any { return sce.BytesAsPayloadText(policy.Held()) },
		"echo":   func() any { return sce.BytesAsPayloadText(policy.Echo()) },
		"relays": func() any { return policy.Relays() },
		"errors": func() any { return policy.Errors() },
	}))
}

// A top-level final hands its done event the pairs of its <donedata>, each read
// from the machine's fields when the state is entered; a pair whose value does
// not fit its type is left out and the others still cross.
func TestAFinalHandsItsDoneEventItsParams(t *testing.T) {
	policy := static_donedata.NewStaticDonedataPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_donedata", drive[static_donedata.StaticDonedataState, static_donedata.StaticDonedataEvent](&policy, map[string]func() any{
		"count": func() any { return policy.Count() },
	}))
}

// A top-level final whose <donedata> names a record in its `<content expr>` hands
// its done event the pairs of the record's fields, read when the state is entered.
func TestAFinalHandsItsDoneEventTheRecordItsContentNames(t *testing.T) {
	policy := static_donedata_record.NewStaticDonedataRecordPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_donedata_record", drive[static_donedata_record.StaticDonedataRecordState, static_donedata_record.StaticDonedataRecordEvent](&policy, map[string]func() any{
		"shown": func() any {
			shown := policy.Shown()
			return map[string]any{"layout": shown.Layout().String(), "zoom": shown.Zoom()}
		},
	}))
}

// A top-level final whose <donedata> is inline <content> hands its done event the
// text as the string it spells, with no script engine to read it as a number.
func TestAFinalHandsItsDoneEventTheTextItsContentSpells(t *testing.T) {
	policy := static_donedata_content.NewStaticDonedataContentPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_donedata_content", drive[static_donedata_content.StaticDonedataContentState, static_donedata_content.StaticDonedataContentEvent](&policy, map[string]func() any{
		"count": func() any { return policy.Count() },
	}))
}

// A top-level final whose <donedata> carries a <content expr> that names one value
// hands its done event that value as its whole data: a number as its digits, a
// string quoted, and one that cannot be computed as the empty string.
func TestAFinalHandsItsDoneEventTheValueItsContentNames(t *testing.T) {
	t.Run("a number", func(t *testing.T) {
		policy := static_donedata_content.NewStaticDonedataContentPolicy()
		policy.SessionID = sce.GenerateSessionID()
		replay(t, "static_donedata_content_value", drive[static_donedata_content.StaticDonedataContentState, static_donedata_content.StaticDonedataContentEvent](&policy, map[string]func() any{
			"count": func() any { return policy.Count() },
		}))
	})
	t.Run("a string", func(t *testing.T) {
		policy := static_donedata_content.NewStaticDonedataContentPolicy()
		policy.SessionID = sce.GenerateSessionID()
		replay(t, "static_donedata_content_text", drive[static_donedata_content.StaticDonedataContentState, static_donedata_content.StaticDonedataContentEvent](&policy, map[string]func() any{
			"count": func() any { return policy.Count() },
		}))
	})
	t.Run("a value that cannot be computed", func(t *testing.T) {
		policy := static_donedata_content.NewStaticDonedataContentPolicy()
		policy.SessionID = sce.GenerateSessionID()
		replay(t, "static_donedata_content_lost", drive[static_donedata_content.StaticDonedataContentState, static_donedata_content.StaticDonedataContentEvent](&policy, map[string]func() any{
			"count": func() any { return policy.Count() },
		}))
	})
}

// The `eventexpr` of a <send> is a string computed from the machine's fields when
// the send runs, and names the event the send delivers.
func TestASendsEventIsNamedWhenItRuns(t *testing.T) {
	policy := static_send_event.NewStaticSendEventPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_event", drive[static_send_event.StaticSendEventState, static_send_event.StaticSendEventEvent](&policy, map[string]func() any{
		"pings":    func() any { return policy.Pings() },
		"pongs":    func() any { return policy.Pongs() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// The `targetexpr` of a <send> is a string computed from the machine's fields when
// the send runs, held to the routes the document declares as `sce:targets`
// (docs/adr/0005, decision 3): the send goes by the entry that matches, and a value
// in none of them is error.communication with nothing sent.
func TestASendsTargetIsChosenAmongTheDeclaredRoutes(t *testing.T) {
	policy := static_send_target.NewStaticSendTargetPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_target", drive[static_send_target.StaticSendTargetState, static_send_target.StaticSendTargetEvent](&policy, map[string]func() any{
		"landed":  func() any { return policy.Landed() },
		"refused": func() any { return policy.Refused() },
	}))
}

// The `typeexpr` of a <send> is a string computed from the machine's fields when
// the send runs, held to the processors the document declares as `sce:types`
// (docs/adr/0005, decision 3): the send is delivered by the processor the matching
// entry names, and a value in none of them is error.execution with nothing sent.
func TestASendsTypeIsChosenAmongTheDeclaredProcessors(t *testing.T) {
	policy := static_send_type.NewStaticSendTypePolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_type", drive[static_send_type.StaticSendTypeState, static_send_type.StaticSendTypeEvent](&policy, map[string]func() any{
		"landed":  func() any { return policy.Landed() },
		"refused": func() any { return policy.Refused() },
	}))
}

// The `delayexpr` of a <send> is a string computed from the machine's fields when
// the send runs, and read as the CSS2 time it must be; the machine runs on a
// manual clock, which the scenario's `advance_ms` and `advance_us` steps move on.
func TestASendsDelayIsComputedWhenItRuns(t *testing.T) {
	policy := static_send_delay.NewStaticSendDelayPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_delay", drive[static_send_delay.StaticSendDelayState, static_send_delay.StaticSendDelayEvent](&policy, map[string]func() any{
		"wait":     func() any { return policy.Wait() },
		"beats":    func() any { return policy.Beats() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// The `sendidexpr` of a <cancel> is a string computed from the machine's fields
// when the cancel runs, the id of the delayed send it removes; the machine runs
// on a manual clock, which the scenario's `advance_ms` steps move on.
func TestACancelRemovesTheSendItsIdNames(t *testing.T) {
	policy := static_cancel_expr.NewStaticCancelExprPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_cancel_expr", drive[static_cancel_expr.StaticCancelExprState, static_cancel_expr.StaticCancelExprEvent](&policy, map[string]func() any{
		"a_fired":  func() any { return policy.AFired() },
		"b_fired":  func() any { return policy.BFired() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// childHostBook is the child hosts a machine's host was asked for, in the order
// asked, and what each child asked of its host. A child owns the host it was
// given, so each host is made here (open) and writes into the book this reads.
type childHostBook struct{ children []*bookedChild }

// bookedChild is one child host the machine's host was asked for.
type bookedChild struct {
	invoke    string
	start     int
	candidate string
	calls     []any
	taken     int
	announced bool
}

// open is the machine's host being asked for the host of a child its `invoke`
// started: `candidate` is the stem of the document when the invoke names one of
// several, and empty for a child written inline.
func (b *childHostBook) open(invoke, candidate string) *bookedChild {
	start := 1
	for _, child := range b.children {
		if child.invoke == invoke {
			start++
		}
	}
	child := &bookedChild{invoke: invoke, start: start, candidate: candidate}
	b.children = append(b.children, child)
	return child
}

// call is the child asking its host for `action`, with `args` in the order the
// document gives them.
func (c *bookedChild) call(action string, args ...any) {
	c.calls = append(c.calls, map[string]any{"action": action, "args": append([]any{}, args...)})
}

// take is the children asked for or called since it was last called, oldest asked
// first, each as a scenario's `child_hosts` writes it: the invoke, the start of
// that invoke, the candidate's document stem where the invoke names one, and the
// calls made in this step alone. A child asked for earlier that called nothing
// since has no entry.
func (b *childHostBook) take() []any {
	fresh := []any{}
	for _, child := range b.children {
		calls := append([]any{}, child.calls[child.taken:]...)
		if child.announced && len(calls) == 0 {
			continue
		}
		child.taken = len(child.calls)
		child.announced = true
		entry := map[string]any{"invoke": child.invoke, "start": child.start, "host_calls": calls}
		if child.candidate != "" {
			entry["candidate"] = child.candidate
		}
		fresh = append(fresh, entry)
	}
	return fresh
}

// recordedWorkerHost is the host a `worker` child of `static_child_host` acts
// through.
type recordedWorkerHost struct{ child *bookedChild }

func (h recordedWorkerHost) Started()              { h.child.call("started") }
func (h recordedWorkerHost) Finished(steps uint32) { h.child.call("finished", steps) }

// recordingParentHost is the host of `static_child_host`: it declares no act of
// its own, and answers a host for each start of `worker`.
type recordingParentHost struct{ book *childHostBook }

func (h recordingParentHost) ActionsForWorker() static_child_host.StaticChildHostSceSynthInvokeWorkerActions {
	return recordedWorkerHost{h.book.open("worker", "")}
}

// recordedFirstHost and recordedSecondHost are the hosts of the two candidates of
// `static_child_host_hybrid`, each with an act of its own.
type recordedFirstHost struct{ child *bookedChild }

func (h recordedFirstHost) FirstRan() { h.child.call("first_ran") }

type recordedSecondHost struct{ child *bookedChild }

func (h recordedSecondHost) SecondRan() { h.child.call("second_ran") }

// recordingHybridParentHost answers the host for the candidate it is asked about,
// under the stem of that candidate's document, and for no other.
type recordingHybridParentHost struct{ book *childHostBook }

func (h recordingHybridParentHost) ActionsForWork0jStaticHostedFirst() static_child_host_hybrid.StaticHostedFirstActions {
	return recordedFirstHost{h.book.open("work", "static_hosted_first")}
}

func (h recordingHybridParentHost) ActionsForWork0jStaticHostedSecond() static_child_host_hybrid.StaticHostedSecondActions {
	return recordedSecondHost{h.book.open("work", "static_hosted_second")}
}

// A child that declares `<sce:action>`s is built with the host its parent's host
// answers for it, each time the invocation starts, and what the child asked of
// that host is what the scenario's `child_hosts` holds.
func TestEachStartOfAChildIsGivenAHostOfItsOwn(t *testing.T) {
	book := &childHostBook{}
	policy := static_child_host.NewStaticChildHostPolicy(recordingParentHost{book})
	policy.SessionID = sce.GenerateSessionID()
	m := drive[static_child_host.StaticChildHostState, static_child_host.StaticChildHostEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
	})
	m.childHosts = book.take
	replay(t, "static_child_host", m)
}

// A hybrid `<invoke>` is given the host answered for the candidate it starts, and
// for no other.
func TestACandidateIsGivenTheHostAnsweredForIt(t *testing.T) {
	book := &childHostBook{}
	policy := static_child_host_hybrid.NewStaticChildHostHybridPolicy(recordingHybridParentHost{book})
	policy.SessionID = sce.GenerateSessionID()
	m := drive[static_child_host_hybrid.StaticChildHostHybridState, static_child_host_hybrid.StaticChildHostHybridEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
	})
	m.childHosts = book.take
	replay(t, "static_child_host_hybrid", m)
}

// A child session that talks to a Mesh peer is given a router of its own by the
// factory the driver registers as the machine's host (SCE_MESH.md, Child
// Sessions in Mesh): what it sends is recorded under its invoke and start, and a
// step's `invoke` reaches it through that router, a grandchild's through the
// router its parent's router answered for it.
func TestAChildIsGivenAMeshRouterOfItsOwn(t *testing.T) {
	policy := static_child_mesh.NewStaticChildMeshPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_child_mesh", drive[static_child_mesh.StaticChildMeshState, static_child_mesh.StaticChildMeshEvent](&policy, map[string]func() any{
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A child session an <invoke> started is driven through its parent by
// autoforward, takes the events it waits for in order, and its end reaches the
// parent as `done.invoke`, which the parent counts.
func TestAnInvokedChildIsDrivenAndCounted(t *testing.T) {
	policy := static_invoke.NewStaticInvokePolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_invoke", drive[static_invoke.StaticInvokeState, static_invoke.StaticInvokeEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
	}))
}

// staticInvokeTree drives the tree machine, restoring it between the steps that
// say so: it saves the machine, discards it and restores it from the text, the
// restored tree carrying on where the saved one stood (docs/adr/0045, section 8).
// The clock its child asks its host for is served by no host here, which the
// child does not read.
func staticInvokeTree(t *testing.T) machine {
	t.Helper()
	type tree = static_invoke_tree.StaticInvokeTreePolicy
	start := func() (*tree, *sce.Engine[static_invoke_tree.StaticInvokeTreeState, static_invoke_tree.StaticInvokeTreeEvent]) {
		policy := static_invoke_tree.NewStaticInvokeTreePolicy()
		if err := policy.SetSessionIdentity("fixture-root", scegotest.FixtureIncarnation); err != nil {
			t.Fatal(err)
		}
		engine := sce.NewEngine[static_invoke_tree.StaticInvokeTreeState, static_invoke_tree.StaticInvokeTreeEvent](&policy)
		engine.SetClock(sce.NewManualClock(0))
		if err := engine.Initialize(); err != nil {
			t.Fatal(err)
		}
		return &policy, engine
	}
	policy, engine := start()
	settle := func() {
		for i := 0; i < settleTicks; i++ {
			engine.Tick()
		}
	}
	settle()
	return machine{
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settle()
		},
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		advance: engine.AdvanceTimeUs,
		state: func() string {
			var atomic []string
			for _, state := range engine.GetActiveStates() {
				if !policy.IsCompoundState(state) {
					atomic = append(atomic, state.String())
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0]
		},
		configuration: func() []string {
			var ids []string
			for _, state := range engine.GetActiveStates() {
				ids = append(ids, state.String())
			}
			return ids
		},
		ended:    func() bool { return engine.IsInFinalState() },
		donedata: func() string { return engine.DonedataAtFinal() },
		variables: map[string]func() any{
			"answers": func() any { return policy.Answers() },
			"reports": func() any { return policy.Reports() },
		},
		restore: func() {
			saved, err := static_invoke_tree.StaticInvokeTreeSaveAt(engine, savedAtMs)
			if err != nil {
				t.Fatalf("the tree saves: %v", err)
			}
			// Through its text, as a state that crossed a process boundary would.
			again, err := sce.SavedStateFromJSON(saved.ToJSON())
			if err != nil {
				t.Fatalf("the saved text reads: %v", err)
			}
			next := static_invoke_tree.NewStaticInvokeTreePolicy()
			restored, err := static_invoke_tree.StaticInvokeTreeRestoreAt(&next, again, sce.NewManualClock(0), savedAtMs)
			if err != nil {
				t.Fatalf("the tree restores: %v", err)
			}
			policy, engine = &next, restored
		},
	}
}

func TestAnInvokeTreeRestoresBetweenItsSteps(t *testing.T) {
	replay(t, "static_invoke_tree", staticInvokeTree(t))
}

// One document started four times at once by `src`, each start handed its
// camera's number: the machine tells the four apart by the id it sends to, the
// number each sends back and the id each ends under, and lets one recover at a
// time. A channel handed N ends at its (N+1)th fault, which only a child that
// holds its own number and its own count does.
func TestFourChildrenOfOneDocumentAreToldApart(t *testing.T) {
	policy := static_invoke_channels.NewStaticInvokeChannelsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_invoke_channels", drive[static_invoke_channels.StaticInvokeChannelsState, static_invoke_channels.StaticInvokeChannelsEvent](&policy, map[string]func() any{
		"mending": func() any { return policy.Mending() },
		"mended":  func() any { return policy.Mended() },
		"queued":  func() any { return policy.Queued() },
		"grants":  func() any { return policy.Grants() },
		"mends":   func() any { return policy.Mends() },
		"retired": func() any { return policy.Retired() },
	}))
}

// staticInvokeChannels drives the four channels' machine, restoring it between
// the steps that say so: it saves the tree, discards it and restores it from the
// text, each of the sessions of the one document resumed under its own invoke id
// where it stood (docs/adr/0045, section 8).
func staticInvokeChannels(t *testing.T) machine {
	t.Helper()
	type channels = static_invoke_channels.StaticInvokeChannelsPolicy
	start := func() (*channels, *sce.Engine[static_invoke_channels.StaticInvokeChannelsState, static_invoke_channels.StaticInvokeChannelsEvent]) {
		policy := static_invoke_channels.NewStaticInvokeChannelsPolicy()
		if err := policy.SetSessionIdentity("fixture-root", scegotest.FixtureIncarnation); err != nil {
			t.Fatal(err)
		}
		engine := sce.NewEngine[static_invoke_channels.StaticInvokeChannelsState, static_invoke_channels.StaticInvokeChannelsEvent](&policy)
		engine.SetClock(sce.NewManualClock(0))
		if err := engine.Initialize(); err != nil {
			t.Fatal(err)
		}
		return &policy, engine
	}
	policy, engine := start()
	settle := func() {
		for i := 0; i < settleTicks; i++ {
			engine.Tick()
		}
	}
	settle()
	return machine{
		send: func(name, data string) {
			engine.RaiseExternalByName(name, data)
			settle()
		},
		resolves: func(name string) bool {
			_, ok := engine.ResolveEventByName(name)
			return ok
		},
		advance: engine.AdvanceTimeUs,
		state: func() string {
			var atomic []string
			for _, state := range engine.GetActiveStates() {
				if !policy.IsCompoundState(state) {
					atomic = append(atomic, state.String())
				}
			}
			if len(atomic) != 1 {
				return fmt.Sprintf("<%d active atomic states>", len(atomic))
			}
			return atomic[0]
		},
		configuration: func() []string {
			var ids []string
			for _, state := range engine.GetActiveStates() {
				ids = append(ids, state.String())
			}
			return ids
		},
		ended:    func() bool { return engine.IsInFinalState() },
		donedata: func() string { return engine.DonedataAtFinal() },
		variables: map[string]func() any{
			"mending": func() any { return policy.Mending() },
			"mended":  func() any { return policy.Mended() },
			"queued":  func() any { return policy.Queued() },
			"grants":  func() any { return policy.Grants() },
			"mends":   func() any { return policy.Mends() },
			"retired": func() any { return policy.Retired() },
		},
		restore: func() {
			saved, err := static_invoke_channels.StaticInvokeChannelsSaveAt(engine, savedAtMs)
			if err != nil {
				t.Fatalf("the tree saves: %v", err)
			}
			// Through its text, as a state that crossed a process boundary would.
			again, err := sce.SavedStateFromJSON(saved.ToJSON())
			if err != nil {
				t.Fatalf("the saved text reads: %v", err)
			}
			next := static_invoke_channels.NewStaticInvokeChannelsPolicy()
			restored, err := static_invoke_channels.StaticInvokeChannelsRestoreAt(&next, again, sce.NewManualClock(0), savedAtMs)
			if err != nil {
				t.Fatalf("the tree restores: %v", err)
			}
			policy, engine = &next, restored
		},
	}
}

func TestFourChildrenOfOneDocumentAreEachResumedWhereTheyStood(t *testing.T) {
	replay(t, "static_invoke_channels_restored", staticInvokeChannels(t))
}

// An <invoke> hands its child the values its <param>s and `namelist` name, as
// they stand when the invoke executes, after the entry actions, and once.
func TestAnInvokeHandsItsChildItsValuesOnce(t *testing.T) {
	policy := static_invoke_params.NewStaticInvokeParamsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_invoke_params", drive[static_invoke_params.StaticInvokeParamsState, static_invoke_params.StaticInvokeParamsEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
	}))
}

// A string an <invoke> hands its child is held to the bound the child declared,
// in bytes: a value past it is left out and raises `error.execution`, and the
// child still starts.
func TestAStringHandedToAChildIsHeldToItsBoundInBytes(t *testing.T) {
	policy := static_invoke_string.NewStaticInvokeStringPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_invoke_string", drive[static_invoke_string.StaticInvokeStringState, static_invoke_string.StaticInvokeStringEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
		"errors":    func() any { return policy.Errors() },
	}))
}

// A child's variable of `optional<T>` is handed the whole optional value its
// <param> computes (docs/adr/0055, step 10): a value of `T` present, `null` and an
// absent variable absent, and one past the bound the child declared left out.
func TestAChildsOptionalVariableIsHandedAnOptionalValue(t *testing.T) {
	policy := static_invoke_optional.NewStaticInvokeOptionalPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_invoke_optional", drive[static_invoke_optional.StaticInvokeOptionalState, static_invoke_optional.StaticInvokeOptionalEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
		"errors":    func() any { return policy.Errors() },
	}))
}

// Leaving the state that holds an <invoke> cancels the child, which then ends
// nothing and counts nothing.
func TestLeavingTheStateOfAnInvokeCancelsTheChild(t *testing.T) {
	policy := static_invoke.NewStaticInvokePolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_invoke_abort", drive[static_invoke.StaticInvokeState, static_invoke.StaticInvokeEvent](&policy, map[string]func() any{
		"completed": func() any { return policy.Completed() },
	}))
}

// A <history> remembers what its parent held when it was left, and entering it
// brings that back: the shallow one the child that was active, the deep one the
// atomic states below, and a deep one of a <parallel> both regions at once. The
// scenario states the whole active configuration of each step.
func TestAHistoryBringsBackWhatItsParentHeld(t *testing.T) {
	policy := static_history.NewStaticHistoryPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_history", drive[static_history.StaticHistoryState, static_history.StaticHistoryEvent](&policy, map[string]func() any{
		"resumed": func() any { return policy.Resumed() },
	}))
}

// Four delayed sends armed on entering a state are delivered when each is due,
// two due the same moment in the order they were sent, and the last takes the
// machine to its final state; the machine runs on a manual clock, which the
// scenario's `advance_ms` steps move on.
func TestTimersDeliverEachSendWhenItIsDue(t *testing.T) {
	policy := static_timers.NewStaticTimersPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_timers", drive[static_timers.StaticTimersState, static_timers.StaticTimersEvent](&policy, map[string]func() any{
		"trace": func() any { return policy.Trace() },
	}))
}

// The same machine stopped: a <cancel> by the id of the longest send removes that
// one and no other, so the machine never ends.
func TestStoppingCancelsTheSendItsIdNamesAndNoOther(t *testing.T) {
	policy := static_timers.NewStaticTimersPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_timers_stop", drive[static_timers.StaticTimersState, static_timers.StaticTimersEvent](&policy, map[string]func() any{
		"trace": func() any { return policy.Trace() },
	}))
}

// The `idlocation` of a <send> names a string variable the machine writes the id
// it generates for the send to, which a later <cancel sendidexpr> names; the
// machine runs on a manual clock, which the scenario's `advance_ms` steps move
// on.
func TestASendHandsTheDocumentAnIdACancelCanName(t *testing.T) {
	policy := static_send_idlocation.NewStaticSendIdlocationPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_idlocation", drive[static_send_idlocation.StaticSendIdlocationState, static_send_idlocation.StaticSendIdlocationEvent](&policy, map[string]func() any{
		"first_fired":  func() any { return policy.FirstFired() },
		"second_fired": func() any { return policy.SecondFired() },
		"refusals":     func() any { return policy.Refusals() },
	}))
}

// The `<content expr>` of a <send> names a record, which crosses as the pairs of
// its fields: a record variable and the payload of the event the transition is
// on, taken whole.
func TestASendCarriesTheRecordItsContentNames(t *testing.T) {
	policy := static_send_content.NewStaticSendContentPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_content", drive[static_send_content.StaticSendContentState, static_send_content.StaticSendContentEvent](&policy, map[string]func() any{
		"shown": func() any {
			shown := policy.Shown()
			return map[string]any{"layout": shown.Layout().String(), "zoom": shown.Zoom()}
		},
		"received": func() any { return policy.Received().String() },
		"level":    func() any { return policy.Level() },
		"relays":   func() any { return policy.Relays() },
	}))
}

// The `namelist` of a <send> names variables the machine holds, each carried as
// the pair `<param name="x" expr="x"/>` it abbreviates, an enum value among
// them as the name its enum declares.
func TestASendCarriesTheVariablesItsNamelistNames(t *testing.T) {
	policy := static_send_namelist.NewStaticSendNamelistPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_namelist", drive[static_send_namelist.StaticSendNamelistState, static_send_namelist.StaticSendNamelistEvent](&policy, map[string]func() any{
		"layout":     func() any { return policy.Layout().String() },
		"zoom":       func() any { return policy.Zoom() },
		"received":   func() any { return policy.Received().String() },
		"level":      func() any { return policy.Level() },
		"deliveries": func() any { return policy.Deliveries() },
	}))
}

// A <send> hands its event the pairs of its <param>s, read from the machine's
// fields when it runs; a value that does not fit its type refuses the message
// whole, one error and nothing sent, and the block ends (docs/adr/0167, D1).
func TestASendCarriesItsParamsAsTheTypedValuesOfTheMachine(t *testing.T) {
	policy := static_send_params.NewStaticSendParamsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_send_params", drive[static_send_params.StaticSendParamsState, static_send_params.StaticSendParamsEvent](&policy, map[string]func() any{
		"total":        func() any { return policy.Total() },
		"ok":           func() any { return policy.Ok() },
		"tag":          func() any { return policy.Tag() },
		"partialTotal": func() any { return policy.PartialTotal() },
		"refusals":     func() any { return policy.Refusals() },
		"followed":     func() any { return policy.Followed() },
	}))
}

// A string variable is held to the UTF-8 bytes it declares, which is what a Go
// string is made of: an assignment past the bound writes nothing, raises
// error.execution and ends its block.
func TestAStringIsHeldToItsBytes(t *testing.T) {
	policy := static_string_capacity.NewStaticStringCapacityPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_string_capacity", drive[static_string_capacity.StaticStringCapacityState, static_string_capacity.StaticStringCapacityEvent](&policy, map[string]func() any{
		"title":    func() any { return policy.Title() },
		"body":     func() any { return policy.Body() },
		"copied":   func() any { return policy.Copied() },
		"measured": func() any { return policy.Measured() },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A regular expression supplied at run time (docs/adr/0149, D3) is a text the
// runtime checked where an event's field was read and where `regexp(t)` made it: a
// text that is none fails the assignment, which leaves the rule as it was, and one
// is handed to an algorithm and sent as a literal the build checked.
func TestARegexpSuppliedAtRunTimeIsCheckedWhereItIsMade(t *testing.T) {
	policy := static_regexp.NewStaticRegexpPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_regexp", drive[static_regexp.StaticRegexpState, static_regexp.StaticRegexpEvent](&policy, map[string]func() any{
		"rule":   func() any { return policy.Rule() },
		"former": func() any { return optionalJSON(policy.Former()) },
		"length": func() any { return policy.Length() },
		"errors": func() any { return policy.Errors() },
	}))
}

// A string literal holds the text its escapes denote, written into the Go source
// through the Go escaper: a quote of either kind, a backslash, a `$`, a control
// character and a character past the Basic Multilingual Plane each arrive as
// themselves.
func TestAStringLiteralHoldsTheTextItsEscapesDenote(t *testing.T) {
	policy := static_string_literal.NewStaticStringLiteralPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_string_literal", drive[static_string_literal.StaticStringLiteralState, static_string_literal.StaticStringLiteralEvent](&policy, map[string]func() any{
		"held":     func() any { return policy.Held() },
		"measured": func() any { return policy.Measured() },
	}))
}

// A bytes variable is held to the bytes it declares, as a string is to its UTF-8
// bytes: an assignment past the bound writes nothing, raises error.execution and
// ends its block. A scenario writes a byte string in hexadecimal, read into the
// byte-exact Latin-1 text the host's reader answers once it is spelled so.
func TestAByteStringIsHeldToItsBound(t *testing.T) {
	policy := static_bytes.NewStaticBytesPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_bytes", drive[static_bytes.StaticBytesState, static_bytes.StaticBytesEvent](&policy, map[string]func() any{
		"frame":   func() any { return sce.BytesAsPayloadText(policy.Frame()) },
		"tail":    func() any { return sce.BytesAsPayloadText(policy.Tail()) },
		"size":    func() any { return policy.Size() },
		"matches": func() any { return policy.Matches() },
		"misses":  func() any { return policy.Misses() },
		"errors":  func() any { return policy.Errors() },
	}))
}

// A host that is handed a byte string is handed a copy of it: the slice is the
// machine's own, and a write into it would change the variable behind its bound.
func TestAHostThatWritesIntoAByteStringItWasHandedChangesNothingOfTheMachine(t *testing.T) {
	policy := static_bytes.NewStaticBytesPolicy()
	policy.SessionID = sce.GenerateSessionID()
	handed := policy.Frame()
	handed[0] = 'z'
	if got := sce.BytesAsPayloadText(policy.Frame()); got != "ab" {
		t.Fatalf("the machine holds %q after a host wrote into its copy, want %q", got, "ab")
	}
}

// A guard calls an imported algorithm with the record's own fields, and the
// call is the package the algorithm's own generation put it in.
func TestAGuardCallsAnImportedAlgorithm(t *testing.T) {
	policy := static_record.NewStaticRecordPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record", drive[static_record.StaticRecordState, static_record.StaticRecordEvent](&policy, map[string]func() any{
		"shown":    func() any { return dayJSON(policy.Shown()) },
		"refusals": func() any { return policy.Refusals() },
	}))
}

// A list the machine keeps is handed to an imported algorithm to be read: a list of
// records is mapped into the type the algorithm's package declares, a list of
// numbers crosses as it is, and the algorithm cannot write the list it was given.
func TestAListIsHandedToAnImportedAlgorithmToBeRead(t *testing.T) {
	policy := static_list_call.NewStaticListCallPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_list_call", drive[static_list_call.StaticListCallState, static_list_call.StaticListCallEvent](&policy, map[string]func() any{
		"entries": func() any { return entriesJSON(policy.Entries()) },
		"ids":     func() any { return policy.Ids() },
		"repeats": func() any { return policy.Repeats() },
		"high":    func() any { return policy.High() },
	}))
}

// A record is handed to an imported algorithm and the record it answers is taken
// back whole: the machine's own type crosses to the one the algorithm's package
// declares and back, for a record the machine holds and for an event's payload.
func TestARecordIsHandedToAnImportedAlgorithmAndTakenBackWhole(t *testing.T) {
	policy := static_record_call.NewStaticRecordCallPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_record_call", drive[static_record_call.StaticRecordCallState, static_record_call.StaticRecordCallEvent](&policy, map[string]func() any{
		"best":    func() any { return entryJSON(policy.Best()) },
		"made":    func() any { return entryJSON(policy.Made()) },
		"large":   func() any { return policy.Large() },
		"debts":   func() any { return policy.Debts() },
		"peaks":   func() any { return policy.Peaks() },
		"settled": func() any { return policy.Settled() },
	}))
}

// A sync run composed of the standard sync rules: each rule an imported
// algorithm, called from a guard or an assignment, and the run's payloads the
// standard event schemas'.
func TestASyncRunIsComposedOfTheStandardSyncRules(t *testing.T) {
	policy := sync_client.NewSyncClientPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "sync_client", drive[sync_client.SyncClientState, sync_client.SyncClientEvent](&policy, map[string]func() any{
		"byToken":     func() any { return policy.ByToken() },
		"fullListing": func() any { return policy.FullListing() },
		"outcome":     func() any { return policy.Outcome() },
		"retryAt":     func() any { return policy.RetryAt() },
		"deleted":     func() any { return policy.Deleted() },
		"uploaded":    func() any { return policy.Uploaded() },
		"discarded":   func() any { return policy.Discarded() },
		"pages":       func() any { return policy.Pages() },
		"refusals":    func() any { return policy.Refusals() },
	}))
}

// todoCopy is one copy of the shared to-do list, as a scenario reads it.
func todoCopy() machine {
	policy := todo_peer.NewTodoPeerPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return drive[todo_peer.TodoPeerState, todo_peer.TodoPeerEvent](&policy, map[string]func() any{
		"node":       func() any { return digits(policy.Node()) },
		"clock":      func() any { return hlcJSON(policy.Clock()) },
		"adds":       func() any { return orsetEntriesJSON(policy.Adds()) },
		"values":     func() any { return todoValuesJSON(policy.Values()) },
		"refusals":   func() any { return policy.Refusals() },
		"agenda":     func() any { return occurrencesJSON(policy.Agenda()) },
		"agendaNext": func() any { return policy.AgendaNext() },
		"full":       func() any { return policy.Full() },
		"denied":     func() any { return policy.Denied() },
	})
}

// A copy of a shared to-do list is replayed through the afternoon the world
// simulation ran it through, as each of the three that took part saw it: every
// event it was given, what it held after each, and what it sent its peers. The
// to-dos it knows are an observed-remove set (`adds`), each field of one is a
// value record kept by its stamp, and the stamps are 64-bit and cross as their
// digits.
func TestACopyOfASharedTodoListIsReplayedAsEachPeerSawIt(t *testing.T) {
	t.Run("alice", func(t *testing.T) { replay(t, "todo_peer_alice", todoCopy()) })
	t.Run("bob", func(t *testing.T) { replay(t, "todo_peer_bob", todoCopy()) })
	t.Run("carol", func(t *testing.T) { replay(t, "todo_peer_carol", todoCopy()) })
}

// recordListCopy is one copy of the standard shared record list
// (sce:std/shared/record_list.scxml), as a scenario reads it.
func recordListCopy() machine {
	return recordListMachine(true)
}

// recordListMachine is that copy, given the router that records when `routed`, and
// no router when not, as a host that attached no link starts it.
func recordListMachine(routed bool) machine {
	policy := record_list.NewRecordListPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return driveRouted[record_list.RecordListState, record_list.RecordListEvent](&policy, map[string]func() any{
		"node":      func() any { return digits(policy.Node()) },
		"clock":     func() any { return hlcJSON(policy.Clock()) },
		"adds":      func() any { return orsetEntriesJSON(policy.Adds()) },
		"values":    func() any { return todoValuesJSON(policy.Values()) },
		"refusals":  func() any { return policy.Refusals() },
		"full":      func() any { return policy.Full() },
		"denied":    func() any { return policy.Denied() },
		"announced": func() any { return policy.Announced() },
	}, routed)
}

// The standard shared record list, its scenarios' machine named by its library name:
// a copy, which sends each change of its own whole by `#people` and takes its peers'
// changes whole (docs/adr/0085). A list a host started tells no parent of the
// registers its changes move, and nothing fails. A copy given no router keeps every
// change it makes (docs/adr/0046). A change and the one it writes over are given in
// their causal order, the only order the list's delivery layer gives.
func TestACopyOfTheStandardRecordListIsReplayedAsEachPeerSawIt(t *testing.T) {
	t.Run("a person", func(t *testing.T) { replay(t, "record_list_person", recordListCopy()) })
	t.Run("alone", func(t *testing.T) { replay(t, "record_list_alone", recordListCopy()) })
	t.Run("offline", func(t *testing.T) { replay(t, "record_list_offline", recordListMachine(false)) })
	t.Run("a change", func(t *testing.T) { replay(t, "record_list_change", recordListCopy()) })
	t.Run("a retire", func(t *testing.T) { replay(t, "record_list_retire", recordListCopy()) })
	t.Run("in causal order", func(t *testing.T) {
		replay(t, "record_list_out_of_causal_order_is_not_given", recordListCopy())
	})
}

// A copy that keeps a journal offers each change to its host and takes it in at the
// verdict of its delivery layer, reporting the outcome; a change taken in
// provisionally is confirmed or withdrawn by its undo record, the suffix after it with
// it; the host's word of the highest own stamp its layer holds raises the clock; and a
// copy built again is given back what was made, a stable state and then the changes
// after its cut, and sends nothing while it is (docs/adr/0083, docs/adr/0085 section
// 7, docs/adr/0093).
func TestACopyOfTheStandardRecordListKeepsAJournalAndIsBuiltAgainFromIt(t *testing.T) {
	t.Run("a journal", func(t *testing.T) { replay(t, "record_list_journal", recordListCopy()) })
	t.Run("provisional", func(t *testing.T) { replay(t, "record_list_provisional", recordListCopy()) })
	t.Run("a raise", func(t *testing.T) { replay(t, "record_list_raise", recordListCopy()) })
	t.Run("a recall", func(t *testing.T) { replay(t, "record_list_recall", recordListCopy()) })
	t.Run("a restore", func(t *testing.T) { replay(t, "record_list_restore", recordListCopy()) })
}

// registerRecord is a `record:Register` (sce:std/shared/record_register) as a host
// reads it: what a shared record list told the statechart that invoked it of one
// register, its count and its first live value with the dot of its write.
type registerRecord interface {
	hlcRecord
	Id() uint32
	Field() uint16
	Count() uint32
	Value() int64
	Text() string
}

// registerJSON is such a record as a scenario states it.
func registerJSON(told registerRecord) any {
	return map[string]any{
		"id": told.Id(), "field": told.Field(), "count": told.Count(), "value": signedDigits(told.Value()),
		"text": told.Text(), "wallTime": signedDigits(told.WallTime()), "counter": told.Counter(),
		"nodeId": digits(told.NodeId()),
	}
}

// registerValueRecord is a `record:RegisterValue` (sce:std/shared/record_value): a
// further live value of a register, with its place in the order of the dots.
type registerValueRecord interface {
	hlcRecord
	Id() uint32
	Field() uint16
	Ordinal() uint32
	Value() int64
	Text() string
}

// registerValuesJSON is a list of such values, in order.
func registerValuesJSON[R registerValueRecord](values []R) any {
	out := make([]any, len(values))
	for i, told := range values {
		out[i] = map[string]any{
			"id": told.Id(), "field": told.Field(), "ordinal": told.Ordinal(), "value": signedDigits(told.Value()),
			"text": told.Text(), "wallTime": signedDigits(told.WallTime()), "counter": told.Counter(),
			"nodeId": digits(told.NodeId()),
		}
	}
	return out
}

// A statechart that invokes the standard record list by its library name is told
// what each register a change moved holds: its count and its values in the order of
// their dots, a count of 0 when every value was written over, and nothing for a write
// the list already held.
func TestAParentIsToldWhatEachRegisterOfItsListHolds(t *testing.T) {
	replay(t, "record_list_parent", recordListParent())
}

// Two changes that clear one value at once, given in both orders, leave the value
// gone with nothing held, and the parent is told each register a change moved once
// (docs/adr/0085, section 9.3).
func TestAListTakesTwoConcurrentClearsInEitherOrder(t *testing.T) {
	replay(t, "record_list_concurrent_clears", recordListParent())
}

// A statechart that invokes a list that keeps a journal is told each change's verdict:
// its registers once it is accepted or held, `peerRefused` once when it is refused, and
// a provisional change as pending, then confirmed or withdrawn (docs/adr/0093,
// section 3.3).
func TestAParentIsToldEachVerdictOfItsList(t *testing.T) {
	replay(t, "record_list_verdict", recordListParent())
}

// recordListParent is one run of record_list_parent, which invokes the list as its
// child, as a scenario reads it.
func recordListParent() machine {
	policy := record_list_parent.NewRecordListParentPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return drive[record_list_parent.RecordListParentState, record_list_parent.RecordListParentEvent](&policy, map[string]func() any{
		"told":   func() any { return policy.Told() },
		"shown":  func() any { return registerJSON(policy.Shown()) },
		"others": func() any { return registerValuesJSON(policy.Others()) },
		// The last change the list refused, absent until there is one: the command at
		// fault and the reason, each by the name its enum declares, record_command and
		// record_refusal (docs/adr/0046, docs/adr/0055), the host's name for the command
		// and whether the change was withdrawn (record_refused's second revision,
		// docs/adr/0093).
		"refused": func() any {
			refused, ok := policy.Refused().Get()
			if !ok {
				return nil
			}
			return map[string]any{
				"id": refused.Id(), "field": refused.Field(), "kind": refused.Kind().String(),
				"reason": refused.Reason().String(), "command": digits(refused.Command()),
				"withdrawn": refused.Withdrawn(),
			}
		},
		"refusedCount":   func() any { return policy.RefusedCount() },
		"pendingCount":   func() any { return policy.PendingCount() },
		"confirmedCount": func() any { return policy.ConfirmedCount() },
	})
}

// presenceCopy is one copy of the list of who is online, as a scenario reads it.
func presenceCopy() machine {
	policy := presence_peer.NewPresencePeerPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return drive[presence_peer.PresencePeerState, presence_peer.PresencePeerEvent](&policy, map[string]func() any{
		"node":     func() any { return policy.Node() },
		"hub":      func() any { return policy.Hub() },
		"ttl":      func() any { return policy.Ttl() },
		"lease":    func() any { return policy.Lease() },
		"online":   func() any { return presenceEntriesJSON(policy.Online()) },
		"serial":   func() any { return policy.Serial() },
		"lost":     func() any { return policy.Lost() },
		"refusals": func() any { return policy.Refusals() },
	})
}

// A copy of the list of who is online is replayed through the afternoon the world
// simulation ran it through, as each of the three that took part saw it: every
// event it was given, the time that passed between them (its entries are let go by
// the machine's own delayed send, on the manual clock `drive` gives it), what it held
// after each, and what it sent its peers.
func TestACopyOfWhoIsOnlineIsReplayedAsEachPeerSawIt(t *testing.T) {
	t.Run("alice", func(t *testing.T) { replay(t, "presence_peer_alice", presenceCopy()) })
	t.Run("bob", func(t *testing.T) { replay(t, "presence_peer_bob", presenceCopy()) })
	t.Run("the hub", func(t *testing.T) { replay(t, "presence_peer_server", presenceCopy()) })
}

// sheetCopy is one copy of the shared sheet, as a scenario reads it.
func sheetCopy() machine {
	policy := sheet_peer.NewSheetPeerPolicy()
	policy.SessionID = sce.GenerateSessionID()
	return drive[sheet_peer.SheetPeerState, sheet_peer.SheetPeerEvent](&policy, map[string]func() any{
		"node":     func() any { return digits(policy.Node()) },
		"hub":      func() any { return policy.Hub() },
		"clock":    func() any { return hlcJSON(policy.Clock()) },
		"cells":    func() any { return lwwCellsJSON(policy.Cells()) },
		"rows":     func() any { return rgaNodesJSON(policy.Rows()) },
		"gone":     func() any { return rgaGonesJSON(policy.Gone()) },
		"cols":     func() any { return rgaNodesJSON(policy.Cols()) },
		"goneCols": func() any { return rgaGonesJSON(policy.GoneCols()) },
		"shown":    func() any { return sheetShownJSON(policy.Shown()) },
		"lamport":  func() any { return digits(policy.Lamport()) },
		"orphans":  func() any { return policy.Orphans() },
		"refusals": func() any { return policy.Refusals() },
	})
}

// A copy of a shared sheet of numbers is replayed the same way: its cells merged
// by the standard `lww_write`, its rows and columns placed by `rga_insert` and
// taken out by `rga_remove`, and its clock moved by `hlc_send` and `hlc_receive`,
// with what the hub passes on to the other copies held send by send.
func TestACopyOfASharedSheetIsReplayedAsEachPeerSawIt(t *testing.T) {
	t.Run("alice", func(t *testing.T) { replay(t, "sheet_peer_alice", sheetCopy()) })
	t.Run("bob", func(t *testing.T) { replay(t, "sheet_peer_bob", sheetCopy()) })
	t.Run("the hub", func(t *testing.T) { replay(t, "sheet_peer_server", sheetCopy()) })
}

// An error ends the block it stands in (W3C SCXML 4.9): the statements after a
// failed `<assign>`, after a failed `<if>` cond, or inside a branch that failed
// do not run, while the next block does.
func TestAnErrorEndsTheBlockItStandsIn(t *testing.T) {
	policy := static_block_ends.NewStaticBlockEndsPolicy()
	policy.SessionID = sce.GenerateSessionID()
	replay(t, "static_block_ends", drive[static_block_ends.StaticBlockEndsState, static_block_ends.StaticBlockEndsEvent](&policy, map[string]func() any{
		"a":           func() any { return policy.A() },
		"b":           func() any { return policy.B() },
		"afterAssign": func() any { return policy.AfterAssign() },
		"thenRan":     func() any { return policy.ThenRan() },
		"elseRan":     func() any { return policy.ElseRan() },
		"afterIf":     func() any { return policy.AfterIf() },
		"inBranch":    func() any { return policy.InBranch() },
		"afterBranch": func() any { return policy.AfterBranch() },
		"afterOk":     func() any { return policy.AfterOk() },
		"errors":      func() any { return policy.Errors() },
	}))
}

// scenarioHost keeps what a machine asked of its host as a scenario writes it:
// the name the document gives the action, and its arguments in the order the
// document gives them.
type scenarioHost struct{ calls []any }

func (h *scenarioHost) ShowAttempts(count uint32, exhausted bool) {
	h.calls = append(h.calls, map[string]any{"action": "showAttempts", "args": []any{count, exhausted}})
}

// ShowDue takes arguments that may be absent as `optional.Of[T]` (docs/adr/0055,
// step 10), which a scenario states as `null` when absent and as the value
// when present.
func (h *scenarioHost) ShowDue(day optional.Of[int32], urgent optional.Of[bool]) {
	h.calls = append(h.calls, map[string]any{"action": "showDue", "args": []any{optionalJSON(day), optionalJSON(urgent)}})
}

// take is the calls made since it was last called, oldest first, and forgets them.
func (h *scenarioHost) take() []any {
	taken := h.calls
	h.calls = nil
	if taken == nil {
		return []any{}
	}
	return taken
}

// A native host action takes the machine's variables as typed arguments, each
// read when the call is made, and the host the scenario's `host_calls` are read
// from records them: one call per entry of `idle`, with the datamodel as it
// stood.
func TestAHostActionTellsItsHostWhatTheDatamodelHeld(t *testing.T) {
	host := &scenarioHost{}
	policy := static_host_call.NewStaticHostCallPolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	m := drive[static_host_call.StaticHostCallState, static_host_call.StaticHostCallEvent](&policy, map[string]func() any{})
	m.hostCalls = host.take
	replay(t, "static_host_call", m)
}

// dutyHost is a host of `static_host_duty`, a machine that states a duty
// (docs/adr/0038). It declares what it does with the duties in its own type and
// keeps what the machine asked of it as a scenario writes it: the name the
// document gives the action and no arguments, since none of its actions takes one.
type dutyHost struct {
	realization sce.ActionRealization
	calls       []any
}

func (h *dutyHost) Realization() sce.ActionRealization { return h.realization }

func (h *dutyHost) note(action string) {
	h.calls = append(h.calls, map[string]any{"action": action, "args": []any{}})
}

func (h *dutyHost) StartKeepalive() { h.note("start_keepalive") }
func (h *dutyHost) NoteEngaged()    { h.note("note_engaged") }
func (h *dutyHost) StopKeepalive()  { h.note("stop_keepalive") }

// take is the calls made since it was last called, oldest first, and forgets them.
func (h *dutyHost) take() []any {
	taken := h.calls
	h.calls = nil
	if taken == nil {
		return []any{}
	}
	return taken
}

// A duty is taken on entering `engaged` and given back on leaving it, beside a
// notice. The scenario's host only simulates, so the machine is built for it on
// purpose (docs/adr/0038): the host's calls are what `host_calls` is read from.
func TestAHostDutyIsTakenOnEntryAndGivenBackOnExit(t *testing.T) {
	host := &dutyHost{realization: sce.ActionSimulates}
	policy := static_host_duty.NewSimulatedStaticHostDutyPolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	m := drive[static_host_duty.StaticHostDutyState, static_host_duty.StaticHostDutyEvent](&policy, map[string]func() any{})
	m.hostCalls = host.take
	replay(t, "static_host_duty", m)
}

// leaseHost is a host of `static_lease` (docs/adr/0172, D2): it keeps
// `heard_ms` in its own row, which a scenario's `inputs` writes with no call
// into the machine, answers it when a turn opens, and keeps what the machine
// asked of it as a scenario writes it.
type leaseHost struct {
	heard uint64
	calls []any
}

func (h *leaseHost) Hear() {
	h.calls = append(h.calls, map[string]any{"action": "hear", "args": []any{}})
}

func (h *leaseHost) HeardMs() uint64 { return h.heard }

// give writes the host's row: the input `name` is answered by `value` from the
// next turn on.
func (h *leaseHost) give(name string, value json.RawMessage) error {
	if name != "heard_ms" {
		return fmt.Errorf("static_lease declares no input `%s`", name)
	}
	return json.Unmarshal(value, &h.heard)
}

// take is the calls made since it was last called, oldest first, and forgets them.
func (h *leaseHost) take() []any {
	taken := h.calls
	h.calls = nil
	if taken == nil {
		return []any{}
	}
	return taken
}

// The host keeps `heard_ms` in its own row and writes it with no call into the
// machine, which samples it, and the instant its turn opened at, as each turn
// opens (docs/adr/0172, D2 and D3): the lease is re-armed for one lease after
// the receipt whatever the lateness of the turn, and a probe's two reads of the
// input, either side of the host's act, are the turn's one sample.
func TestALeaseExpiresOneLeaseAfterItsPeerWasLastHeard(t *testing.T) {
	host := &leaseHost{}
	policy := static_lease.NewStaticLeasePolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	m := prepare[static_lease.StaticLeaseState, static_lease.StaticLeaseEvent](&policy, map[string]func() any{
		"lease_ms": func() any { return policy.LeaseMs() },
		"rearmed":  func() any { return policy.Rearmed() },
		"before":   func() any { return policy.Before() },
		"after":    func() any { return policy.After() },
	})
	m.hostCalls = host.take
	m.input = host.give
	replay(t, "static_lease", m)
}

// recordingHost keeps what a machine asked of its host, as `(value…)` text.
type recordingHost struct{ calls []string }

func (h *recordingHost) ShowAttempts(count uint32, exhausted bool) {
	h.calls = append(h.calls, fmt.Sprintf("%d,%t", count, exhausted))
}

// ShowDue records an argument that may be absent as `none` and a present one as
// its value, so a present `false` is told from an absent one.
func (h *recordingHost) ShowDue(day optional.Of[int32], urgent optional.Of[bool]) {
	text := func(present string, ok bool) string {
		if !ok {
			return "none"
		}
		return present
	}
	d, dayPresent := day.Get()
	u, urgentPresent := urgent.Get()
	h.calls = append(h.calls, text(fmt.Sprintf("%d", d), dayPresent)+","+text(fmt.Sprintf("%t", u), urgentPresent))
}

func (h *recordingHost) Report(next uint8) {
	h.calls = append(h.calls, fmt.Sprintf("%d", next))
}

// A host action takes the machine's variables as typed arguments, each read when
// the call is made: one call per entry of `idle`, with the datamodel as it
// stood.
func TestAHostActionTakesTypedDatamodelArguments(t *testing.T) {
	host := &recordingHost{}
	policy := static_host_call.NewStaticHostCallPolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_host_call.StaticHostCallState, static_host_call.StaticHostCallEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}
	for i := 0; i < 4; i++ {
		engine.RaiseExternalByName("retry", "")
		engine.Step()
	}
	// The fourth retry finds `attempts < 3` false and re-enters nothing.
	want := []string{"0,false", "1,false", "2,false", "3,true"}
	if !reflect.DeepEqual(host.calls, want) {
		t.Errorf("the host heard %v, want %v", host.calls, want)
	}
}

// A host action takes an argument that may be absent as `optional.Of[T]`
// (docs/adr/0055, step 10), so the host tells a day from no day, and a present
// `false` from an absent flag: `plan` gives `due` a day and leaves `urgent`
// absent, `escalate` gives `urgent` a value, and `unplan` makes `due` absent and
// `urgent` false.
func TestAHostActionTakesAnArgumentThatMayBeAbsent(t *testing.T) {
	host := &recordingHost{}
	policy := static_host_call.NewStaticHostCallPolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_host_call.StaticHostCallState, static_host_call.StaticHostCallEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}
	for _, event := range []string{"plan", "escalate", "unplan"} {
		engine.RaiseExternalByName(event, "")
		engine.Step()
	}
	want := []string{"0,false", "7,none", "7,true", "none,false"}
	if !reflect.DeepEqual(host.calls, want) {
		t.Errorf("the host heard %v, want %v", host.calls, want)
	}
}

// An argument that cannot be computed is a failure, not a wrapped value: the
// host is not called, `error.execution` is raised in the call's place, and the
// block the call stands in ends (docs/adr/0167, D4).
func TestAnArgumentThatOverflowsStopsTheCallAndRaisesAnError(t *testing.T) {
	host := &recordingHost{}
	policy := static_host_call_arguments.NewStaticHostCallArgumentsPolicy(host)
	policy.SessionID = sce.GenerateSessionID()
	engine := sce.NewEngine[static_host_call_arguments.StaticHostCallArgumentsState, static_host_call_arguments.StaticHostCallArgumentsEvent](&policy)
	if err := engine.Initialize(); err != nil {
		t.Fatal(err)
	}

	engine.RaiseExternalByName("fine", "")
	engine.Step()
	if want := []string{"251"}; !reflect.DeepEqual(host.calls, want) {
		t.Errorf("250 + 1 fits a uint8: the host heard %v, want %v", host.calls, want)
	}
	if got := policy.Errors(); got != 0 {
		t.Errorf("errors = %d, want 0", got)
	}
	if got := policy.Followed(); got != 1 {
		t.Errorf("the element after a call that was made runs: followed = %d, want 1", got)
	}

	engine.RaiseExternalByName("overflow", "")
	engine.Step()
	if want := []string{"251"}; !reflect.DeepEqual(host.calls, want) {
		t.Errorf("250 + 10 does not fit, so the host is not called with 4: it heard %v, want %v", host.calls, want)
	}
	if got := policy.Errors(); got != 1 {
		t.Errorf("error.execution was raised and the machine saw it: errors = %d, want 1", got)
	}
	if got := policy.Followed(); got != 1 {
		t.Errorf("the refused call ends its block, so the element after it does not run: followed = %d, want 1", got)
	}
}
