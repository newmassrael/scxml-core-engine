-- SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
-- SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
--
-- W3C SCXML B.2: JSON.stringify / JSON.parse (ECMAScript standard)
--
-- Single Source of Truth for JSON support in both C++ LuaEngine and Rust
-- sce-rust-lua. Do NOT duplicate this logic elsewhere.
--
-- C++:  #include via CMake-generated string literal
-- Rust: include_str!() at compile time

-- `JSON` is a member of `_sce_engine` too (ecma_semantics.lua, which every
-- engine loads first, says why), and the functions below call each other
-- through it, so a document variable named `JSON` leaves them whole.
JSON = {}
_sce_engine.JSON = JSON

-- A finite number as ECMAScript's Number::toString spells it, radix 10 (the one
-- spelling SCE writes on every engine: ARCHITECTURE.md, "JSON Number Text
-- (Single Source of Truth)", cases in tests/json_text/real_text.json): the
-- fewest digits that read back as the same double, in decimal notation when
-- 1e-6 <= |x| < 1e21 and as d[.ddd]e[+-]n otherwise, no fraction on a whole
-- value and "0" for either zero. `tostring` is not it: %.14g writes pi as
-- 3.1415926535898 and 1e15 as 1e+15.
--
-- The digits are those of the first precision at which a decimal reads back,
-- and `%e` rounds the exact value to nearest, so of the decimals of that length
-- this is the nearest. The nearest is not always the one that reads back: below
-- a power of two the neighbouring double is half as far, so the nearest decimal
-- there can fall outside the interval that reads as the value while the one
-- unit above it lies inside (2^-44 is 5.6843418860808014...e-14, which reads
-- back as 5.684341886080802e-14 but not as ...801e-14). Each precision therefore
-- tries the rounded decimal and then the next one up. Only `sub`, `format`,
-- `tonumber` and `table.concat` are used, for the reason the string arm below
-- gives. The helpers are `JSON._` members rather than file-local functions
-- because the C11 embed loads this file one chunk at a time and a local would
-- not be visible to the chunk after it.

-- d[.ddd]e[+-]dd as its digit characters and its decimal exponent.
function JSON._split_decimal(text)
    local digit_list = {}
    local mark = #text
    for i = 1, #text do
        local c = _sce_engine.string.sub(text, i, i)
        if c == "e" then
            mark = i
            break
        elseif c ~= "." then
            digit_list[#digit_list + 1] = c
        end
    end
    return digit_list, _sce_engine.tonumber(_sce_engine.string.sub(text, mark + 1))
end

-- The decimal of the same digit count one unit higher in its last place.
function JSON._next_decimal_above(digit_list, exponent)
    local above = {}
    for i = 1, #digit_list do above[i] = digit_list[i] end
    local i = #above
    while i >= 1 and above[i] == "9" do
        above[i] = "0"
        i = i - 1
    end
    if i >= 1 then
        above[i] = _sce_engine.string.format("%d", _sce_engine.tonumber(above[i]) + 1)
    else
        -- All nines carry out of the first digit: 1 followed by zeros.
        above[1] = "1"
        exponent = exponent + 1
    end
    return above, exponent
end

function JSON._decimal_text(digit_list, exponent)
    local head = digit_list[1]
    if #digit_list > 1 then head = head .. "." .. _sce_engine.table.concat(digit_list, "", 2) end
    return head .. "e" .. _sce_engine.string.format("%d", exponent)
end

function JSON._number_text(v)
    if v == 0 then return "0" end
    local sign = ""
    if v < 0 then
        sign = "-"
        v = -v
    end
    -- Seventeen digits always read back, so the search below has an answer.
    local digit_list, exponent = _sce_engine.JSON._split_decimal(_sce_engine.string.format("%.16e", v))
    for p = 0, 15 do
        local rounded, rounded_exponent = _sce_engine.JSON._split_decimal(_sce_engine.string.format("%." .. p .. "e", v))
        if _sce_engine.tonumber(_sce_engine.JSON._decimal_text(rounded, rounded_exponent)) == v then
            digit_list, exponent = rounded, rounded_exponent
            break
        end
        local above, above_exponent = _sce_engine.JSON._next_decimal_above(rounded, rounded_exponent)
        if _sce_engine.tonumber(_sce_engine.JSON._decimal_text(above, above_exponent)) == v then
            digit_list, exponent = above, above_exponent
            break
        end
    end
    local digits = _sce_engine.table.concat(digit_list)
    local k = #digits
    -- The value is 0.<digits> * 10^point; the specification's `k` and `n`.
    local point = exponent + 1
    local function zeros(n)
        local z = {}
        for i = 1, n do z[i] = "0" end
        return _sce_engine.table.concat(z)
    end
    local out
    if k <= point and point <= 21 then
        out = digits .. zeros(point - k)
    elseif 0 < point and point <= 21 then
        out = _sce_engine.string.sub(digits, 1, point) .. "." .. _sce_engine.string.sub(digits, point + 1)
    elseif -6 < point and point <= 0 then
        out = "0." .. zeros(-point) .. digits
    else
        local power = point - 1
        local head = _sce_engine.string.sub(digits, 1, 1)
        if k > 1 then head = head .. "." .. _sce_engine.string.sub(digits, 2) end
        local power_sign = "+"
        if power < 0 then
            power_sign = "-"
            power = -power
        end
        out = head .. "e" .. power_sign .. _sce_engine.string.format("%d", power)
    end
    return sign .. out
end

function JSON.stringify(v, indent)
    local t = _sce_engine.type(v)
    if v == nil then return "null"
    elseif t == "boolean" then return v and "true" or "false"
    elseif t == "number" then
        if v ~= v then return "null" end
        -- Not `v == math.huge`: go-lua defines `math.huge` as the largest
        -- finite double, which would write that value as `null`. `v - v` is 0
        -- for every finite value and NaN for an infinity.
        if v - v ~= 0 then return "null" end
        -- A whole number of Lua's integer subtype (5.3 and later; the
        -- engines without `math.type` have none) is its digits, which no
        -- double carries past 2^53.
        if _sce_engine.math.type and _sce_engine.math.type(v) == "integer" then return _sce_engine.string.format("%d", v) end
        return _sce_engine.JSON._number_text(v)
    elseif t == "string" then
        -- Escaped character by character rather than with `gsub`, because the
        -- Lua behind the six backends is not one Lua: go-lua ships no `gsub`
        -- at all -- its string library comments the whole pattern family out
        -- -- so a pattern-based escape worked on four engines and raised on
        -- the fifth. It surfaced as a structured `<data>` that could not be
        -- read there at all, since a table of strings recurses through here.
        -- Only `sub`, `byte`, `format` and `table.concat` are used below, and
        -- every Lua this file is loaded into has those.
        --
        -- C0 controls are escaped as `\uXXXX` rather than passed through:
        -- RFC 8259 forbids them raw, so emitting one produced JSON that no
        -- parser had to accept -- including this file's own. The five with
        -- a short form take it: SCE writes a string one way on every engine
        -- (ARCHITECTURE.md, "JSON Text (Single Source of Truth)").
        local out = {'"'}
        for i = 1, #v do
            local c = _sce_engine.string.sub(v, i, i)
            if c == '\\' then out[#out+1] = '\\\\'
            elseif c == '"' then out[#out+1] = '\\"'
            elseif c == '\b' then out[#out+1] = '\\b'
            elseif c == '\f' then out[#out+1] = '\\f'
            elseif c == '\n' then out[#out+1] = '\\n'
            elseif c == '\r' then out[#out+1] = '\\r'
            elseif c == '\t' then out[#out+1] = '\\t'
            elseif _sce_engine.string.byte(c) < 32 then out[#out+1] = _sce_engine.string.format('\\u%04x', _sce_engine.string.byte(c))
            else out[#out+1] = c end
        end
        out[#out+1] = '"'
        return _sce_engine.table.concat(out)
    elseif t == "table" then
        -- Detect arrays: all keys must be positive integers.
        -- Handles sparse tables (gaps emit "null") by iterating to max index.
        -- Guard: if max_idx > count * 2, treat as object to prevent memory explosion
        -- from extreme sparse tables like {[1000000]=true}.
        local max_idx = 0
        local count = 0
        local is_arr = true
        for k, _ in _sce_engine.pairs(v) do
            if _sce_engine.type(k) == "number" and k > 0 and k == _sce_engine.math.floor(k) then
                count = count + 1
                if k > max_idx then max_idx = k end
            else
                is_arr = false
                break
            end
        end
        is_arr = is_arr and count > 0 and max_idx <= count * 2
        if is_arr then
            local parts = {}
            for i = 1, max_idx do
                parts[i] = (v[i] ~= nil) and _sce_engine.JSON.stringify(v[i]) or "null"
            end
            return "[" .. _sce_engine.table.concat(parts, ",") .. "]"
        else
            local keys = {}
            for k, _ in _sce_engine.pairs(v) do
                keys[#keys+1] = k
            end
            _sce_engine.table.sort(keys, function(a, b)
                return _sce_engine.tostring(a) < _sce_engine.tostring(b)
            end)
            local parts = {}
            for _, k in _sce_engine.ipairs(keys) do
                parts[#parts+1] = _sce_engine.JSON.stringify(_sce_engine.tostring(k)) .. ":" .. _sce_engine.JSON.stringify(v[k])
            end
            return "{" .. _sce_engine.table.concat(parts, ",") .. "}"
        end
    end
    return "null"
end

-- ECMA-262 15.12.2 / RFC 8259: JSON.parse, as a parser.
--
-- ⚠ This used to rewrite the text into Lua source and `load` it in an empty
-- environment. Two things followed, and both were silent:
--
--   * it accepted what is not JSON. `2 + 3` is a Lua expression, so the
--     rewrite produced `return 2 + 3` and the "parse" answered 5, where
--     ECMA-262 requires a SyntaxError. That reached far past an author
--     calling `JSON.parse`: the C11 backend decodes an arriving `_event.data`
--     through this shape, so a payload that was an EXPRESSION got evaluated
--     at the receiving boundary and a payload that was a CALL ran.
--     The ECMAScript data model gives an arriving payload three readings --
--     XML, JSON, space-normalized string -- and "whatever Lua makes of it"
--     is not one of them.
--   * `gsub` is not in every Lua this file is loaded into. go-lua comments
--     the whole pattern family out, so this half raised there while
--     `JSON.stringify` above was written specifically to avoid it.
--
-- Only `sub`, `byte`, `char`, `format`, `tonumber` and `table.concat` are
-- used below, which every Lua this file reaches has, and nothing is run.
--
-- Split into `JSON._*` functions rather than one closure because the C11
-- backend loads this file as a sequence of `luaL_dostring` chunks split on
-- BLANK LINES: a local from one chunk does not exist in the next, and a
-- function long enough to be split silently fails to compile and leaves
-- `JSON.parse` nil. Fields of the global table resolve at call time, so
-- splitting between them is harmless. Keep each function blank-line free.
--
-- Returns `value, true` on success and `nil, false` on anything that is not
-- JSON. A caller taking only the first return keeps the old contract; one
-- that must tell JSON `null` from "not JSON" -- the event-payload decoders
-- must -- takes the second.
--
-- A text is read to the containers, one inside another, that every runtime
-- reads one to (docs/adr/0087, "Amendment (2026-12-25)"), and one that opens
-- another is not JSON to this reader: `open` below is how many a value stands
-- in. Without it the reader descends until Lua's own stack is spent, which is
-- an error of the chunk that asked, at a depth of each Lua's choosing.
JSON._MAX_DEPTH = 64

function JSON._skip_ws(s, i)
    local n = #s
    while i <= n do
        local c = _sce_engine.string.sub(s, i, i)
        if c == " " or c == "\t" or c == "\n" or c == "\r" then
            i = i + 1
        else
            return i
        end
    end
    return i
end

-- RFC 8259 §7's `\uXXXX`, as UTF-8 bytes. Encoded by hand rather than with
-- `utf8.char`, which is Lua 5.3+ and this file reaches older interpreters.
function JSON._utf8(cp)
    if cp < 0x80 then return _sce_engine.string.char(cp) end
    if cp < 0x800 then
        return _sce_engine.string.char(0xC0 + _sce_engine.math.floor(cp / 0x40), 0x80 + cp % 0x40)
    end
    if cp < 0x10000 then
        return _sce_engine.string.char(0xE0 + _sce_engine.math.floor(cp / 0x1000),
                           0x80 + _sce_engine.math.floor(cp / 0x40) % 0x40,
                           0x80 + cp % 0x40)
    end
    return _sce_engine.string.char(0xF0 + _sce_engine.math.floor(cp / 0x40000),
                       0x80 + _sce_engine.math.floor(cp / 0x1000) % 0x40,
                       0x80 + _sce_engine.math.floor(cp / 0x40) % 0x40,
                       0x80 + cp % 0x40)
end

-- `i` is at the opening quote. Returns value, next index, ok.
function JSON._parse_string(s, i)
    local n = #s
    i = i + 1
    local out = {}
    while i <= n do
        local c = _sce_engine.string.sub(s, i, i)
        if c == '"' then
            return _sce_engine.table.concat(out), i + 1, true
        elseif c == "\\" then
            local esc = _sce_engine.string.sub(s, i + 1, i + 1)
            i = i + 2
            if esc == '"' then out[#out+1] = '"'
            elseif esc == "\\" then out[#out+1] = "\\"
            elseif esc == "/" then out[#out+1] = "/"
            elseif esc == "b" then out[#out+1] = "\b"
            elseif esc == "f" then out[#out+1] = "\f"
            elseif esc == "n" then out[#out+1] = "\n"
            elseif esc == "r" then out[#out+1] = "\r"
            elseif esc == "t" then out[#out+1] = "\t"
            elseif esc == "u" then
                local hex = _sce_engine.string.sub(s, i, i + 3)
                local cp = (#hex == 4) and _sce_engine.tonumber(hex, 16) or nil
                if cp == nil then return nil, i, false end
                i = i + 4
                -- A character outside the BMP is written as a surrogate
                -- pair, and the two halves are one character.
                if cp >= 0xD800 and cp <= 0xDBFF and _sce_engine.string.sub(s, i, i + 1) == "\\u" then
                    local lo = _sce_engine.tonumber(_sce_engine.string.sub(s, i + 2, i + 5), 16)
                    if lo ~= nil and lo >= 0xDC00 and lo <= 0xDFFF then
                        cp = 0x10000 + (cp - 0xD800) * 0x400 + (lo - 0xDC00)
                        i = i + 6
                    end
                end
                out[#out+1] = _sce_engine.JSON._utf8(cp)
            else
                return nil, i, false
            end
        elseif _sce_engine.string.byte(c) < 32 then
            -- RFC 8259 §7 forbids a raw control character inside a string.
            return nil, i, false
        else
            out[#out+1] = c
            i = i + 1
        end
    end
    return nil, i, false
end

-- RFC 8259 §6. Deliberately stricter than `tonumber`, which accepts hex,
-- leading `+` and Lua's own spellings -- none of which are JSON.
function JSON._parse_number(s, i)
    local n = #s
    local start = i
    if _sce_engine.string.sub(s, i, i) == "-" then i = i + 1 end
    -- RFC 8259 §6's `int` is `0` or `[1-9][0-9]*`: a leading zero is not a
    -- JSON number. `tonumber` takes `01` happily, which is the kind of
    -- difference that makes a reader's accepted set its host language's
    -- rather than the grammar's.
    local first = _sce_engine.string.byte(s, i)
    if first == nil or first < 48 or first > 57 then return nil, i, false end
    if first == 48 then
        i = i + 1
        local after = _sce_engine.string.byte(s, i)
        if after ~= nil and after >= 48 and after <= 57 then return nil, i, false end
    else
        while i <= n do
            local b = _sce_engine.string.byte(s, i)
            if b >= 48 and b <= 57 then i = i + 1 else break end
        end
    end
    if _sce_engine.string.sub(s, i, i) == "." then
        i = i + 1
        local frac = 0
        while i <= n do
            local b = _sce_engine.string.byte(s, i)
            if b >= 48 and b <= 57 then i = i + 1; frac = frac + 1 else break end
        end
        if frac == 0 then return nil, i, false end
    end
    local e = _sce_engine.string.sub(s, i, i)
    if e == "e" or e == "E" then
        i = i + 1
        local sign = _sce_engine.string.sub(s, i, i)
        if sign == "+" or sign == "-" then i = i + 1 end
        local expd = 0
        while i <= n do
            local b = _sce_engine.string.byte(s, i)
            if b >= 48 and b <= 57 then i = i + 1; expd = expd + 1 else break end
        end
        if expd == 0 then return nil, i, false end
    end
    local num = _sce_engine.tonumber(_sce_engine.string.sub(s, start, i - 1))
    if num == nil then return nil, i, false end
    return num, i, true
end

-- 1-based, the way every other sequence in this datamodel is; the
-- ECMAScript-to-Lua frontend rewrites `[0]` to `[1]`.
function JSON._parse_array(s, i, open)
    i = _sce_engine.JSON._skip_ws(s, i + 1)
    local arr = {}
    if _sce_engine.string.sub(s, i, i) == "]" then return arr, i + 1, true end
    local count = 0
    while true do
        local v, ni, ok = _sce_engine.JSON._parse_value(s, i, open)
        if not ok then return nil, ni, false end
        count = count + 1
        arr[count] = v
        i = _sce_engine.JSON._skip_ws(s, ni)
        local c = _sce_engine.string.sub(s, i, i)
        if c == "," then
            i = i + 1
        elseif c == "]" then
            return arr, i + 1, true
        else
            return nil, i, false
        end
    end
end

function JSON._parse_object(s, i, open)
    i = _sce_engine.JSON._skip_ws(s, i + 1)
    local obj = {}
    if _sce_engine.string.sub(s, i, i) == "}" then return obj, i + 1, true end
    while true do
        i = _sce_engine.JSON._skip_ws(s, i)
        if _sce_engine.string.sub(s, i, i) ~= '"' then return nil, i, false end
        local key, ki, kok = _sce_engine.JSON._parse_string(s, i)
        if not kok then return nil, ki, false end
        i = _sce_engine.JSON._skip_ws(s, ki)
        if _sce_engine.string.sub(s, i, i) ~= ":" then return nil, i, false end
        local v, ni, ok = _sce_engine.JSON._parse_value(s, i + 1, open)
        if not ok then return nil, ni, false end
        obj[key] = v
        i = _sce_engine.JSON._skip_ws(s, ni)
        local c = _sce_engine.string.sub(s, i, i)
        if c == "," then
            i = i + 1
        elseif c == "}" then
            return obj, i + 1, true
        else
            return nil, i, false
        end
    end
end

-- JSON `null` has no Lua value of its own; `nil` is what this datamodel
-- reads as absent, and the third return is what tells a caller the parse
-- succeeded rather than refused.
function JSON._parse_value(s, i, open)
    i = _sce_engine.JSON._skip_ws(s, i)
    if i > #s then return nil, i, false end
    local c = _sce_engine.string.sub(s, i, i)
    if c == '"' then return _sce_engine.JSON._parse_string(s, i) end
    if c == "{" or c == "[" then
        if open >= _sce_engine.JSON._MAX_DEPTH then return nil, i, false end
        if c == "{" then return _sce_engine.JSON._parse_object(s, i, open + 1) end
        return _sce_engine.JSON._parse_array(s, i, open + 1)
    end
    if _sce_engine.string.sub(s, i, i + 3) == "true" then return true, i + 4, true end
    if _sce_engine.string.sub(s, i, i + 4) == "false" then return false, i + 5, true end
    if _sce_engine.string.sub(s, i, i + 3) == "null" then return nil, i + 4, true end
    return _sce_engine.JSON._parse_number(s, i)
end

-- The whole-document read, and the only place that answers "was this JSON?"
-- separately from "what was it?". JSON `null` and a refusal are both `nil`,
-- and the event-payload decoders have to tell them apart: one binds
-- `_event.data` to the datamodel's absent value, the other falls through to
-- the data model's string reading of an arriving payload.
function JSON._parse_document(s)
    if _sce_engine.type(s) ~= "string" or s == "" then return nil, false end
    local value, i, ok = _sce_engine.JSON._parse_value(s, 1, 0)
    if not ok then return nil, false end
    i = _sce_engine.JSON._skip_ws(s, i)
    -- RFC 8259: one value, and nothing after it. Trailing text is how
    -- `2 + 3` used to get in.
    if i <= #s then return nil, false end
    return value, true
end

-- ECMA-262 15.12.2 shape: ONE value, `nil` when the text is not JSON.
--
-- ⚠ One value on purpose. Returning the `ok` flag from here too changed what
-- `JSON.parse(x)` means in an expression: a `return JSON.parse(x)` in tail
-- position propagates every return, and the Python backend's lupa bridge
-- surfaced that as a tuple — measured, by the ECMA-262 semantics table, which
-- is the only place in this repository that evaluates the call bare.
function JSON.parse(s)
    local value = _sce_engine.JSON._parse_document(s)
    return value
end


-- A value as it leaves this engine: `v` itself, or an error for one whose
-- containers nest past the depth a text is read to, which one that holds itself
-- does (docs/adr/0246, D2). The error fails the evaluation the value was made
-- for, so the document meets `error.execution` where the value left and no
-- reader meets a text it refuses.
--
-- For the engines whose values leave as text `JSON.stringify` wrote in here,
-- C11's and Swift's: the generated chunk asks this around the expression. The
-- others copy a value out in their host's language and count there, under the
-- same sentence.
function JSON._carried_out(v)
    if not _sce_engine.JSON._nests_within(v, 0) then
        _sce_engine.error("the value nests deeper than the " .. _sce_engine.JSON._MAX_DEPTH
            .. " levels a value leaves its script engine at, or holds itself")
    end
    return v
end

-- Whether no container of `v`, which stands in `stands_in` others, stands in
-- as many as the bound. The walk goes no deeper than that, so a value that holds
-- itself ends it like any other.
function JSON._nests_within(v, stands_in)
    if _sce_engine.type(v) ~= "table" then return true end
    if stands_in >= _sce_engine.JSON._MAX_DEPTH then return false end
    for _, member in _sce_engine.pairs(v) do
        if not _sce_engine.JSON._nests_within(member, stands_in + 1) then return false end
    end
    return true
end
