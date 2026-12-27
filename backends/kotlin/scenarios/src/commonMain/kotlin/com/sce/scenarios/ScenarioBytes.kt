// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A replay scenario as the Kotlin replays read it (docs/SCE_ACCEPTED_SUBSET.md §2.18,
// "A replay scenario"; sce-build/crates/emit/src/scenario_replay.rs). A byte string is written
// `{"hex": "<digits>"}`, two hexadecimal digits a byte, either case, and a machine's
// wire writes one as the text of its bytes, each byte the character of that code
// point: a scenario is read into that spelling as it is read, every value but its
// `deployment`, which is the text of a configuration file and is handed to the
// machine's reader as it is. A replay then hands a step's data to the machine, and
// compares what it holds, as the wire writes them, with no type in hand.

package com.sce.scenarios

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * The wire's text of the bytes [digits] writes, two hexadecimal digits a byte: each
 * byte the character of that code point. Digits that are not two a byte are refused:
 * the vocabulary refuses the scenario (`bytes-hex`), and a replay that went on would
 * hold the machine to a value nobody meant.
 */
fun wireText(digits: String): String {
    require(digits.length % 2 == 0) {
        "a byte string's hex is two digits a byte, and '$digits' is an odd number of digits"
    }
    fun digit(c: Char): Int = when (c) {
        in '0'..'9' -> c - '0'
        in 'a'..'f' -> c - 'a' + 10
        in 'A'..'F' -> c - 'A' + 10
        else -> throw IllegalArgumentException("'$digits' holds a pair that is no hexadecimal byte")
    }
    val text = StringBuilder(digits.length / 2)
    for (at in digits.indices step 2) {
        text.append(Char(digit(digits[at]) * 16 + digit(digits[at + 1])))
    }
    return text.toString()
}

/**
 * [value] with every byte string in it, an object whose one member is `hex`, written
 * as the machine's wire writes one ([wireText]).
 */
fun bytesAsWire(value: JsonElement): JsonElement = when (value) {
    is JsonObject -> {
        val digits = value["hex"]
        if (value.size == 1 && digits != null) {
            require(digits is JsonPrimitive && digits.isString) {
                "a byte string's hex is a text of hexadecimal digits"
            }
            JsonPrimitive(wireText(digits.content))
        } else {
            JsonObject(value.mapValues { (_, member) -> bytesAsWire(member) })
        }
    }
    is JsonArray -> JsonArray(value.map(::bytesAsWire))
    else -> value
}

/**
 * [scenario] as a replay reads it: every byte string it states outside its
 * `deployment` written as the machine's wire writes one.
 */
fun asReplayed(scenario: JsonObject): JsonObject =
    JsonObject(scenario.mapValues { (key, member) -> if (key == "deployment") member else bytesAsWire(member) })
