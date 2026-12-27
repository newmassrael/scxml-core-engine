// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A replay scenario as the Go replays read it (docs/SCE_ACCEPTED_SUBSET.md §2.18,
// "A replay scenario"; sce-build/crates/emit/src/scenario_replay.rs). A byte string is
// written `{"hex": "<digits>"}`, two hexadecimal digits a byte, either case, and
// a machine's wire writes one as the text of its bytes, each byte the character
// of that code point: a scenario is read into that spelling as it is read, every
// value but its `deployment`, which is the text of a configuration file and is
// handed to the machine's reader as it is. A replay then hands a step's data to
// the machine, and compares what it holds, as the wire writes them, with no type
// in hand. Shared by the replays of the static scenarios and of the host feature
// scenarios.

package static_datamodel

import (
	"bytes"
	"encoding/hex"
	"encoding/json"
	"fmt"

	sce "github.com/newmassrael/sce-go-runtime"
)

// readScenarioText is the text of a scenario file as a replay reads it: every
// byte string it states outside its `deployment` written as the machine's wire
// writes one. A number keeps the digits it was written with, so a 64-bit
// integer past what a float holds reads as it was written.
func readScenarioText(text []byte) ([]byte, error) {
	decoder := json.NewDecoder(bytes.NewReader(text))
	decoder.UseNumber()
	var scenario map[string]any
	if err := decoder.Decode(&scenario); err != nil {
		return nil, err
	}
	for key, member := range scenario {
		if key == "deployment" {
			continue
		}
		read, err := bytesAsWire(member)
		if err != nil {
			return nil, fmt.Errorf("%s: %w", key, err)
		}
		scenario[key] = read
	}
	var out bytes.Buffer
	encoder := json.NewEncoder(&out)
	encoder.SetEscapeHTML(false)
	if err := encoder.Encode(scenario); err != nil {
		return nil, err
	}
	return out.Bytes(), nil
}

// bytesAsWire is value with every byte string in it, an object whose one member
// is `hex`, written as the machine's wire writes one. Digits that are not two a
// byte are refused: the vocabulary refuses the scenario (`bytes-hex`), and a
// replay that went on would hold the machine to a value nobody meant.
func bytesAsWire(value any) (any, error) {
	switch v := value.(type) {
	case map[string]any:
		if digits, ok := v["hex"]; ok && len(v) == 1 {
			text, ok := digits.(string)
			if !ok {
				return nil, fmt.Errorf("a byte string's hex is a text of hexadecimal digits")
			}
			raw, err := hex.DecodeString(text)
			if err != nil {
				return nil, fmt.Errorf("%q is no byte string written two hexadecimal digits a byte: %w", text, err)
			}
			return sce.BytesAsPayloadText(raw), nil
		}
		out := make(map[string]any, len(v))
		for key, member := range v {
			read, err := bytesAsWire(member)
			if err != nil {
				return nil, err
			}
			out[key] = read
		}
		return out, nil
	case []any:
		out := make([]any, len(v))
		for at, item := range v {
			read, err := bytesAsWire(item)
			if err != nil {
				return nil, err
			}
			out[at] = read
		}
		return out, nil
	default:
		return value, nil
	}
}
