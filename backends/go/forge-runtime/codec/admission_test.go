// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package codec

import (
	"errors"
	"testing"
)

// The one judge of a chain's entries (docs/adr/0229) refuses in the order
// docs/adr/0199, D5 fixes, and an observer's read judges nothing.

// Each entry of the chain these rules state is one byte, its identity the
// low five bits, bit 4 its mandatory mark and the value 0b11 of bits 5..6
// reserved; 0x01 is known, 0x02 refuses its repeat and the body of 0x03 is
// read by readOneByte from the byte after the carrier.
func testRules() *ChainRules {
	return &ChainRules{
		Site: ChainSite{Codec: "codec", Field: "chain"},
		Known: []KnownIdentity{
			{ID: 0x01},
			{ID: 0x02, RefuseRepeat: true},
			{ID: 0x03, Body: readOneByte},
		},
		IDShift:       0,
		IDMask:        0x1f,
		MandatoryMask: 0x10,
		ReservedMask:  0x60,
		ReservedBits:  0x60,
		BodyAt:        1,
	}
}

// readOneByte reads one byte of a body, and refuses a body of none.
func readOneByte(cursor *SceCursor) error {
	if _, err := cursor.PeekSlice(1); err != nil {
		return err
	}
	return cursor.Advance(1)
}

// readWholeCapacity refuses every body for the capacity of a deployment.
func readWholeCapacity(*SceCursor) error {
	return ErrCapacityExceeded
}

func admit(t *testing.T, set *AdmissionSet, carrier uint64, entry []byte, seen *uint64) (RefusedEntry, bool) {
	t.Helper()
	return admitBy(t, testRules(), set, carrier, entry, seen)
}

// admitBy is admit of the chain rules states.
func admitBy(t *testing.T, rules *ChainRules, set *AdmissionSet, carrier uint64, entry []byte, seen *uint64) (RefusedEntry, bool) {
	t.Helper()
	admission := NewAdmission(set)
	err := ChainAdmit(admission, rules, carrier, entry, 2, seen)
	refused, ok := admission.Refused()
	if ok != (err != nil) {
		t.Fatalf("the error (%v) and the refused entry (%v) disagree", err, ok)
	}
	if err != nil && !errors.Is(err, ErrChainEntryRefused) {
		t.Fatalf("a refusal is ErrChainEntryRefused, got %v", err)
	}
	return refused, ok
}

func TestTheReservedValueIsRefusedFirstWhereTheSetRefusesIt(t *testing.T) {
	var seen uint64
	strict := &AdmissionSet{RefuseUnknownMandatory: true, Reserved: ReservedRefuse}
	refused, ok := admit(t, strict, 0x61, []byte{0x61}, &seen)
	if !ok || refused.Why != RefusalReserved || refused.Identity != 0x01 || refused.Entry != 2 {
		t.Fatalf("a known entry with the reserved value is refused as reserved: %+v", refused)
	}
	if _, ok := admit(t, nil, 0x61, []byte{0x61}, &seen); ok {
		t.Fatal("the document's rules read the reserved value of a chain that does not refuse it")
	}
}

// An entry of the reserved value refuses the frame under a set that leaves the
// value to the chain where the chain's own document refuses it
// (docs/adr/0199, D2), whatever the entry is, and is judged as any other where
// the document says nothing; a set that reads it or refuses it does so of both
// chains.
func TestTheReservedValueIsRefusedByTheDocumentsRulesWhereTheChainRefusesIt(t *testing.T) {
	states := testRules()
	states.RefuseReserved = true
	reads := &AdmissionSet{RefuseUnknownMandatory: true, Reserved: ReservedRead}
	refuses := &AdmissionSet{RefuseUnknownMandatory: true, Reserved: ReservedRefuse}
	// The known 0x01, 0x04, which the chain does not know, and 0x14, which it
	// does not know and is marked mandatory, each of the reserved value.
	for _, carrier := range []uint64{0x61, 0x64, 0x74} {
		mandatory := carrier&0x10 != 0
		for _, c := range []struct {
			name     string
			rules    *ChainRules
			set      *AdmissionSet
			reserved bool
		}{
			{"the document, a chain that refuses it", states, nil, true},
			{"the document, a chain that says nothing", testRules(), nil, false},
			{"a set that reads it, a chain that refuses it", states, reads, false},
			{"a set that refuses it, a chain that says nothing", testRules(), refuses, true},
		} {
			var seen uint64
			refused, ok := admitBy(t, c.rules, c.set, carrier, []byte{byte(carrier)}, &seen)
			switch {
			case c.reserved:
				if !ok || refused.Why != RefusalReserved || refused.Mandatory != mandatory {
					t.Fatalf("%s: %#x is refused as reserved: %+v", c.name, carrier, refused)
				}
			case mandatory:
				if !ok || refused.Why != RefusalUnknownMandatory {
					t.Fatalf("%s: %#x is refused for its mark: %+v", c.name, carrier, refused)
				}
			case ok:
				t.Fatalf("%s: %#x is read: %+v", c.name, carrier, refused)
			}
		}
	}
}

func TestAnUnknownMandatoryEntryIsRefusedOnlyWhereTheSetRefusesIt(t *testing.T) {
	var seen uint64
	refused, ok := admit(t, nil, 0x14, []byte{0x14}, &seen)
	if !ok || refused.Why != RefusalUnknownMandatory || !refused.Mandatory || refused.Site.Field != "chain" {
		t.Fatalf("the document refuses an unknown mandatory entry: %+v", refused)
	}
	if _, ok := admit(t, &AdmissionSet{}, 0x14, []byte{0x14}, &seen); ok {
		t.Fatal("a lenient set reads an unknown mandatory entry past")
	}
	if _, ok := admit(t, nil, 0x04, []byte{0x04}, &seen); ok {
		t.Fatal("an unknown entry not marked mandatory is read past")
	}
}

func TestASecondEntryOfAnIdentityIsRefusedWhereTheChainRefusesItsRepeat(t *testing.T) {
	var seen uint64
	if _, ok := admit(t, nil, 0x01, []byte{0x01}, &seen); ok {
		t.Fatal("the first 0x01 is admitted")
	}
	if _, ok := admit(t, nil, 0x01, []byte{0x01}, &seen); ok {
		t.Fatal("0x01 may repeat")
	}
	if _, ok := admit(t, nil, 0x02, []byte{0x02}, &seen); ok {
		t.Fatal("the first 0x02 is admitted")
	}
	refused, ok := admit(t, nil, 0x02, []byte{0x02}, &seen)
	if !ok || refused.Why != RefusalRepeated {
		t.Fatalf("the second 0x02 is refused as repeated: %+v", refused)
	}
}

func TestAKnownBodyIsReadByTheSetsCodecElseTheDocuments(t *testing.T) {
	var seen uint64
	refused, ok := admit(t, nil, 0x03, []byte{0x03}, &seen)
	if !ok || refused.Why != RefusalMalformedBody || !errors.Is(refused.BodyError, ErrNeedMoreBytes) {
		t.Fatalf("a body of no byte is malformed: %+v", refused)
	}
	seen = 0
	if _, ok := admit(t, nil, 0x03, []byte{0x03, 0xaa, 0xbb}, &seen); ok {
		t.Fatal("the document reads a body's unread bytes past")
	}
	seen = 0
	audit := &AdmissionSet{RefuseUnreadBody: true}
	refused, ok = admit(t, audit, 0x03, []byte{0x03, 0xaa, 0xbb}, &seen)
	if !ok || refused.Why != RefusalUnreadBody {
		t.Fatalf("a set that refuses unread bytes refuses the body's: %+v", refused)
	}
	seen = 0
	capacity := &AdmissionSet{
		RefuseUnreadBody: true,
		Bodies:           []SetBody{{Site: ChainSite{Codec: "codec", Field: "chain"}, ID: 0x03, Codec: "other", Read: readWholeCapacity}},
	}
	refused, ok = admit(t, capacity, 0x03, []byte{0x03, 0xaa}, &seen)
	if !ok || refused.Why != RefusalUnreadBody {
		t.Fatalf("the set's codec reads the body, its capacity no refusal of the entry: %+v", refused)
	}
	seen = 0
	other := &AdmissionSet{
		Bodies: []SetBody{{Site: ChainSite{Codec: "codec", Field: "other"}, ID: 0x03, Codec: "other", Read: readWholeCapacity}},
	}
	if refused, ok := admit(t, other, 0x03, []byte{0x03}, &seen); !ok || refused.Why != RefusalMalformedBody {
		t.Fatalf("a set's body of another chain leaves the document's codec: %+v", refused)
	}
}

func TestAnObserversReadJudgesNothingAndAPartCarriesTheAdmission(t *testing.T) {
	frame := []byte{0x14, 0x14}
	observer := NewSceCursor(frame)
	var seen uint64
	if err := observer.Advance(1); err != nil {
		t.Fatal(err)
	}
	if err := CursorAdmit(&observer, testRules(), 0x14, 0, 0, &seen); err != nil {
		t.Fatalf("an observer's read judges nothing: %v", err)
	}
	participant := NewSceCursor(frame)
	admission := NewAdmission(nil)
	participant.SetAdmission(admission)
	part := participant.Part(frame[1:])
	if part.Admission() != admission {
		t.Fatal("a part carries its parent's admission")
	}
	if err := part.Advance(1); err != nil {
		t.Fatal(err)
	}
	if err := CursorAdmit(&part, testRules(), 0x14, 0, 3, &seen); !errors.Is(err, ErrChainEntryRefused) {
		t.Fatalf("a participant's part judges the entry: %v", err)
	}
	refused, ok := admission.Refused()
	if !ok || refused.Entry != 3 || part.Position() != 1 {
		t.Fatalf("the admission names the refused entry: %+v", refused)
	}
}
