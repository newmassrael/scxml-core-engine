// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package codec

import "errors"

// Admission of a chain's entries (docs/adr/0229).
//
// A chain that states which entries it admits (docs/adr/0173 decision 5,
// docs/adr/0199) is judged by a participant's read, entry by entry as the read
// reaches it, by the admission set the read names; an observer's read judges
// nothing. The read is a participant's where its cursor holds an admission
// (SceCursor.Admission), which a codec's Decode<Codec>Admitting sets for the
// one read. Each chain's rules are a value of its codec's package
// (ChainRules), each set a value of the package whose document names it
// (AdmissionSet), and one function judges every entry (ChainAdmit), as the C
// runtime's sce_forge_chain_admit and the Rust runtime's ChainAdmit::admit do.
// A Go codec keeps every identity a chain knows under a build feature in every
// build, as it keeps every arm (docs/adr/0072).

// Refusal names why an entry is refused (docs/adr/0199, D5). Mirrors
// sce_forge_refusal_t of C.
type Refusal uint8

const (
	// RefusalUnknownMandatory is an identity the chain does not know, marked
	// mandatory, where the set refuses such an entry.
	RefusalUnknownMandatory Refusal = 1
	// RefusalReserved is the value the chain reserves of its carrier, where
	// the set refuses it, or leaves it to the chain and the chain does (D2).
	RefusalReserved Refusal = 2
	// RefusalRepeated is a second entry of a known identity whose repeat the
	// chain refuses.
	RefusalRepeated Refusal = 3
	// RefusalMalformedBody is a known identity's body its codec refuses (D4);
	// the codec's error is the refused entry's BodyError.
	RefusalMalformedBody Refusal = 4
	// RefusalUnreadBody is the bytes a known identity's body leaves unread,
	// where the set refuses them.
	RefusalUnreadBody Refusal = 5
)

// ReservedRule is what a set says of an entry whose carrier holds the value its
// chain reserves (docs/adr/0199, D2). Mirrors sce_forge_reserved_rule_t of C.
type ReservedRule uint8

const (
	// ReservedRead judges the entry as if its chain reserved nothing.
	ReservedRead ReservedRule = 0
	// ReservedRefuse refuses the frame.
	ReservedRefuse ReservedRule = 1
	// ReservedAsStated does what the chain's own document says of the entry: it
	// refuses the frame where the chain states reserved="refuse", and judges
	// the entry as if nothing were reserved where it does not. The rule of the
	// set of the document's own rules, and of no set a document names.
	ReservedAsStated ReservedRule = 2
)

// BodyRead reads a known identity's body from a cursor over the bytes of its
// entry after the identifier carrier (D4): the error its codec refused the body
// with, nil where it read it, the cursor left where it stopped.
type BodyRead func(cursor *SceCursor) error

// ChainSite names the chain of a codec by the codec's name and the chain's
// field (D6).
type ChainSite struct {
	Codec string
	Field string
}

// KnownIdentity is one identity a chain knows, whole, its mark among its bits
// (docs/adr/0199, amendment of 2026-12-10): whether a second entry of it
// refuses the frame, and the read of its body where a codec of the document
// reads it (nil where none does).
type KnownIdentity struct {
	ID           uint64
	RefuseRepeat bool
	Body         BodyRead
}

// ChainRules are the rules of one chain: the identities it knows, ascending;
// the range of the carrier an identity is read off, the bit that marks an
// entry mandatory, the reserved value where the chain reserves one
// (ReservedMask zero where it does not) and whether the chain's own document
// refuses it (RefuseReserved), and the byte a body starts at.
type ChainRules struct {
	Site           ChainSite
	Known          []KnownIdentity
	IDShift        uint
	IDMask         uint64
	MandatoryMask  uint64
	ReservedMask   uint64
	ReservedBits   uint64
	RefuseReserved bool
	BodyAt         int
}

// SetBody is a known identity whose body an admission set reads by a codec of
// its own (docs/adr/0199, amendment of 2026-12-10).
type SetBody struct {
	Site  ChainSite
	ID    uint64
	Codec string
	Read  BodyRead
}

// AdmissionSet is a set of rules a read judges the chains it reads by (D1).
type AdmissionSet struct {
	RefuseUnknownMandatory bool
	Reserved               ReservedRule
	RefuseUnreadBody       bool
	Bodies                 []SetBody
}

// admissionDocument is the rules every document states where it names no set.
var admissionDocument = AdmissionSet{RefuseUnknownMandatory: true, Reserved: ReservedAsStated}

// AdmissionDocument answers the rules every document states where it names no
// set: an unknown mandatory entry refused, the reserved value as each chain
// states it, a body's unread bytes read past.
func AdmissionDocument() *AdmissionSet {
	return &admissionDocument
}

// RefusedEntry is the entry an admission refused: its chain, its place among
// the chain's entries, counted from zero, its identity, whole, whether it was
// marked mandatory, why, and the error its body's codec refused with where that
// is why.
type RefusedEntry struct {
	Site      ChainSite
	Entry     int
	Identity  uint64
	Mandatory bool
	Why       Refusal
	BodyError error
}

// Admission is a participant's read: the set it judges by, and the entry it
// refused once it refused one.
type Admission struct {
	set        *AdmissionSet
	refusedAny bool
	refused    RefusedEntry
}

// NewAdmission answers the admission of a read judged by set, the document's
// rules where set is nil.
func NewAdmission(set *AdmissionSet) *Admission {
	if set == nil {
		set = AdmissionDocument()
	}
	return &Admission{set: set}
}

// Refused answers the entry the read refused, and whether it refused one.
func (a *Admission) Refused() (RefusedEntry, bool) {
	return a.refused, a.refusedAny
}

// ChainIdentity answers the identity, whole, of the entry whose identifier
// carrier is carrier.
func ChainIdentity(rules *ChainRules, carrier uint64) uint64 {
	if rules.IDShift >= 64 {
		return 0
	}
	return (carrier >> rules.IDShift) & rules.IDMask
}

// ChainKnows answers whether the chain knows the identity id (D3).
func ChainKnows(rules *ChainRules, id uint64) bool {
	for _, known := range rules.Known {
		if known.ID == id {
			return true
		}
	}
	return false
}

// chainRefusesReserved answers whether set refuses the entry whose identifier
// carrier is carrier for the value the chain rules states reserves
// (docs/adr/0199, D2).
func chainRefusesReserved(set *AdmissionSet, rules *ChainRules, carrier uint64) bool {
	refuses := false
	switch set.Reserved {
	case ReservedRead:
	case ReservedRefuse:
		refuses = true
	case ReservedAsStated:
		refuses = rules.RefuseReserved
	}
	return refuses && rules.ReservedMask != 0 && carrier&rules.ReservedMask == rules.ReservedBits
}

// ChainAdmit judges the entry of the chain rules states whose identifier
// carrier is carrier, whose bytes are entry and which is the chain's entry
// place, counted from zero, by the set of admission, *seen holding the known
// identities the chain has read before it, which this notes. The order is
// fixed (docs/adr/0199, D5): the reserved value, where the set refuses it
// or leaves it to the chain and the chain does, whatever the entry's mark; then the identity, whole, a known one by its
// repeat and then its body, read by the codec the set names for it, else the
// document's, an unknown one by its mark where the set refuses such an entry.
// A body's codec that refuses for the capacity a deployment gives its value
// (docs/adr/0077 §7) refuses no entry. Answers nil, or ErrChainEntryRefused
// with the entry recorded in the admission.
func ChainAdmit(admission *Admission, rules *ChainRules, carrier uint64, entry []byte, place int, seen *uint64) error {
	set := admission.set
	id := ChainIdentity(rules, carrier)
	at := -1
	for k, known := range rules.Known {
		if known.ID == id {
			at = k
			break
		}
	}
	why := RefusalUnknownMandatory
	var bodyError error
	refused := false
	switch {
	case chainRefusesReserved(set, rules, carrier):
		why = RefusalReserved
		refused = true
	case at < 0:
		if carrier&rules.MandatoryMask != 0 && set.RefuseUnknownMandatory {
			why = RefusalUnknownMandatory
			refused = true
		}
	default:
		bit := uint64(1) << uint(at)
		again := *seen&bit != 0
		*seen |= bit
		if again && rules.Known[at].RefuseRepeat {
			why = RefusalRepeated
			refused = true
			break
		}
		read := rules.Known[at].Body
		for _, body := range set.Bodies {
			if body.ID == id && body.Site == rules.Site {
				read = body.Read
				break
			}
		}
		if read == nil {
			break
		}
		from := rules.BodyAt
		if from > len(entry) {
			from = len(entry)
		}
		cursor := NewSceCursor(entry[from:])
		if err := read(&cursor); err != nil && !errors.Is(err, ErrCapacityExceeded) {
			why = RefusalMalformedBody
			bodyError = err
			refused = true
		} else if set.RefuseUnreadBody && cursor.Remaining() != 0 {
			why = RefusalUnreadBody
			refused = true
		}
	}
	if !refused {
		return nil
	}
	admission.refusedAny = true
	admission.refused = RefusedEntry{
		Site:      rules.Site,
		Entry:     place,
		Identity:  id,
		Mandatory: carrier&rules.MandatoryMask != 0,
		Why:       why,
		BodyError: bodyError,
	}
	return ErrChainEntryRefused
}

// CursorAdmit judges the entry of the chain rules states that the read of
// cursor has just read, from the byte from of the cursor's frame to where it
// stands, whose identifier carrier is carrier and which is the chain's entry
// place (ChainAdmit), where the read is a participant's. An observer's read,
// whose cursor holds no admission, judges nothing and answers nil. Each chain
// that states which entries it admits calls it after each entry its walk reads
// (docs/adr/0229).
func CursorAdmit(cursor *SceCursor, rules *ChainRules, carrier uint64, from int, place int, seen *uint64) error {
	if cursor.admission == nil {
		return nil
	}
	return ChainAdmit(cursor.admission, rules, carrier, cursor.buf[from:cursor.pos], place, seen)
}
