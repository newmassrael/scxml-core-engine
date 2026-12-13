#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Mirrors: c11-mcu.yml
#
# A C11 machine's core links, is weighed and runs on a Cortex-M4 with no C
# library (docs/adr/0110, D3). For each machine of the ADR's set:
#
#   1. LINK. Generate it, compile what the generator wrote with exactly D3's
#      flags, and link it with `-nostdlib -lgcc` and three things only: the four
#      memory functions, the seams its core declares, and a startup for QEMU's
#      `mps2-an386` (backends/c/mcu/). An undefined symbol fails the gate and is
#      named: that is the proof that the core calls nothing hosted (D1).
#   2. WEIGH. `.text`, `.rodata`, `.data` and `.bss` of the machine's own objects
#      (its tables, its behaviour and its doors, with the header-only runtime it
#      pulls in), held to backends/c/mcu/footprint.budget in both directions; the
#      one engine every machine runs on (docs/adr/0224), compiled once into an
#      archive the image takes only the units its tables reach from, is weighed
#      once and held to the same budget, and so is what one machine's image
#      links of it: the units its map file names, which must be the ones the
#      budget names, and their bytes (docs/adr/0224, section 11); the linked
#      image's sections, the libgcc members its map file names and what each
#      figure is made of, section by section, are reported beside.
#   3. RUN. The machine's replay scenario, turned into a C table when the machine
#      is generated (`sce-codegen scenario-table`), so the program reads no file,
#      run under QEMU with semihosting; a unit generated alone runs the program
#      that drives it. QEMU's exit status is the verdict, and a run past
#      RUN_SECONDS fails.
#   4. PAIR. docs/adr/0224's probe: the first machine of PAIR is linked again
#      with the second beside it, and what the second adds to the image is held
#      to its own objects: a second machine costs its tables and its behaviour,
#      and nothing of the engine the first already linked.
#
# What it measured goes to target/c11-mcu/report.md: the toolchain, the flags,
# the board and each figure, which a consumer cites for its own image.
#
# The compiler is Arm's build of the release scripts/install_arm_gnu_toolchain.sh
# pins (`[platform.linux.tools.arm-none-eabi-gcc]` in bx.toml), because the
# budget's figures are that compiler's; the gate puts its `bin/` first on PATH,
# under the release read from the script's own line, from the root the install
# script installs to (ARM_GNU_TOOLCHAIN_ROOT, which the gate's image names for
# the copy it holds). The gate runs in the image its registry entry names
# (`container` in tools/git-hooks/gate_registry.py), which holds the compiler
# and QEMU; anywhere a tool is missing, or the compiler is not that build, the
# gate ends as "could not run" (exit 3), never as a pass.

source "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

MCU_DIR="backends/c/mcu"
BUDGET="$MCU_DIR/footprint.budget"
OUT="target/c11-mcu"
REPORT="$OUT/report.md"
RUN_SECONDS=60
BOARD="mps2-an386"

# The set of docs/adr/0110 D3, one entry each: `name|kind|document|driver`. A
# `machine` is generated as a C11 statechart and its driver, its scenario,
# replayed; any other unit is generated alone and driven by the program its entry
# names, which is weighed as the unit's code is: a `codec`'s writes and reads one
# value of it, and an `algorithm`'s lends it a map whose slots the program holds
# (docs/adr/0154).
# `sce-build/tests/the_c11_mcu_gate_weighs_the_set_its_record_names.rs` holds
# these names to the ADR's and to the budget's.
C11_MCU_SET=(
    "static_counter|machine|sce-build/tests/fixtures/static_datamodel/static_counter.scxml|sce-build/tests/fixtures/static_datamodel/scenarios/static_counter.json"
    "plain_footprint_probe|machine|sce-build/tests/fixtures/no_std/plain_footprint_probe.scxml|backends/c/mcu/scenarios/plain_footprint_probe.json"
    "static_map|machine|sce-build/tests/fixtures/static_datamodel/static_map.scxml|sce-build/tests/fixtures/static_datamodel/scenarios/static_map.json"
    "static_map_take|machine|sce-build/tests/fixtures/static_datamodel/static_map_take.scxml|sce-build/tests/fixtures/static_datamodel/scenarios/static_map_take.json"
    "static_state_algorithm|machine|sce-build/tests/fixtures/static_datamodel/static_state_algorithm.scxml|sce-build/tests/fixtures/static_datamodel/scenarios/static_state_algorithm.json"
    "codec_cbor_map|codec|tests/forge/resources/codec_cbor_map.scxml|backends/c/mcu/codec_main.c"
    "lent_map_any_above|algorithm|sce-build/tests/fixtures/static_datamodel/algorithm_any_above.scxml|backends/c/mcu/lent_map_main.c"
)

# docs/adr/0224, the probe: the first machine is linked again with the second
# beside it, and what the second adds is held to its own objects. Two machines
# of the set that import nothing, so their units name no symbol in common, and
# the first the one whose doors reach every unit of the engine the second's do:
# both run the row walk, and only the first schedules a delayed send, whose
# polling (engine/tick.c) is a unit of its own that the second never names.
PAIR=(plain_footprint_probe static_counter)
# What linking the second machine beside the first may add beyond the second's
# own objects: the alignment the linker pads a section to, never an engine unit.
PAIR_SLACK_BYTES=16

# D3's flags, exactly: every object of an image is compiled with them.
CFLAGS=(-mcpu=cortex-m4 -mthumb -mfloat-abi=hard -mfpu=fpv4-sp-d16 -std=c11 -ffreestanding -nostdlib -Os
        -ffunction-sections -fdata-sections -Wall -Wextra -Wpedantic -Werror)
INCLUDES=(-I backends/c/runtime/include -I backends/c/forge-runtime/include -I "$MCU_DIR")
# The board's own sources, linked beside each machine and weighed with none.
BOARD_SOURCES=("$MCU_DIR/startup.c" "$MCU_DIR/semihosting.c" "$MCU_DIR/seams.c")
# The one engine every C11 machine runs on (docs/adr/0224), every unit of it.
ENGINE_DIR="backends/c/runtime/engine"

# The Arm GNU Toolchain release, read from the one line that pins it, and its
# `bin/` where the install script puts it: ARM_GNU_TOOLCHAIN_ROOT when it is
# set, as the image sets it, else the default that script and bx's store entry
# share. The version check below refuses any other build either way.
ARM_GNU_TOOLCHAIN_REV="$(sed -n 's/^ARM_GNU_TOOLCHAIN_REV="\(.*\)"$/\1/p' scripts/install_arm_gnu_toolchain.sh)"
[[ -n "$ARM_GNU_TOOLCHAIN_REV" ]] \
    || sce_gate_fail "scripts/install_arm_gnu_toolchain.sh states no ARM_GNU_TOOLCHAIN_REV=\"...\" line"
ARM_GNU_TOOLCHAIN_ROOT="${ARM_GNU_TOOLCHAIN_ROOT:-$HOME/.local/share/arm-gnu-toolchain/$ARM_GNU_TOOLCHAIN_REV}"
PATH="$ARM_GNU_TOOLCHAIN_ROOT/bin:$PATH"

for tool in arm-none-eabi-gcc arm-none-eabi-size arm-none-eabi-ar qemu-system-arm timeout; do
    command -v "$tool" >/dev/null 2>&1 \
        || sce_gate_cannot_run "$tool is not on PATH. The compiler is Arm GNU Toolchain $ARM_GNU_TOOLCHAIN_REV under $ARM_GNU_TOOLCHAIN_ROOT, installed by scripts/install_arm_gnu_toolchain.sh (the gate's image holds it; a build machine without docker: [platform.linux.tools.arm-none-eabi-gcc] of bx.toml, bx-provision <alias> --apply); QEMU is the package qemu-system-arm, which the gate's image installs"
done

CODEGEN="$(sce_gate_codegen)"
GCC_VERSION="$(arm-none-eabi-gcc --version | sed -n '1p')"
# Another build of the compiler weighs differently, and the budget is this
# one's: a distribution's arm-none-eabi-gcc found first is a property of the
# machine, not of the tree.
[[ "$GCC_VERSION" == *"Arm GNU Toolchain $ARM_GNU_TOOLCHAIN_REV"* ]] \
    || sce_gate_cannot_run "arm-none-eabi-gcc is '$GCC_VERSION', not Arm GNU Toolchain $ARM_GNU_TOOLCHAIN_REV; install it with scripts/install_arm_gnu_toolchain.sh"
QEMU_VERSION="$(qemu-system-arm --version | sed -n '1p')"
sce_gate_step "$GCC_VERSION; $QEMU_VERSION"

rm -rf "$OUT"
mkdir -p "$OUT"

# shellcheck source=/dev/null
source "$BUDGET"

# Compile `$1` into the object `$2` with D3's flags and any further arguments.
compile() {
    local source="$1" object="$2"
    shift 2
    arm-none-eabi-gcc "${CFLAGS[@]}" "${INCLUDES[@]}" "$@" -c "$source" -o "$object"
}

# `.text .rodata .data .bss` of the objects given, in bytes, summed over every
# section whose name begins with one of the four (`-ffunction-sections` names a
# section per function).
sections() {
    arm-none-eabi-size -A -d "$@" |
        awk '$1 ~ /^\.text/ { t += $2 } $1 ~ /^\.rodata/ { r += $2 }
             $1 ~ /^\.data/ { d += $2 } $1 ~ /^\.bss/ { b += $2 }
             END { printf "%d %d %d %d\n", t, r, d, b }'
}

# Every section of the objects given with its size, largest first, as
# `<bytes> <section> <unit>`, sections of no byte left out. Under
# `-ffunction-sections` and `-fdata-sections` a section is one function or
# one object, and the strings GCC merges are the `.rodata.str1.*` of their
# unit, so the lines of a figure's objects sum to the figure `sections` gives:
# what a decision about a figure reads (docs/adr/0224, section 7).
section_sizes() {
    local object
    for object in "$@"; do
        arm-none-eabi-size -A -d "$object" |
            awk -v unit="$(basename "${object%.o}")" \
                '$1 ~ /^\.(text|rodata|data|bss)/ && $2 + 0 > 0 { printf "%d %s %s\n", $2, $1, unit }'
    done | sort -k1,1nr -k2,2
}

# The board's objects, once for every image.
BOARD_OBJECTS=()
mkdir -p "$OUT/board"
for source in "${BOARD_SOURCES[@]}"; do
    object="$OUT/board/$(basename "${source%.c}").o"
    compile "$source" "$object" || sce_gate_fail "the board's $source does not compile"
    BOARD_OBJECTS+=("$object")
done
# The memory functions with loop-to-call recognition off: each loop would
# otherwise be compiled into a call of the very function it is in (memory.c).
compile "$MCU_DIR/memory.c" "$OUT/board/memory.o" -fno-tree-loop-distribute-patterns \
    || sce_gate_fail "the board's memory functions do not compile"
BOARD_OBJECTS+=("$OUT/board/memory.o")

# The engine, once for every image: each unit compiled with D3's flags into one
# archive, from which a link takes only the units a machine's tables reach (the
# walk they name, and the history and parallel procedures only a document with
# a <history> or a <parallel> names), as a deployment's linker would.
ENGINE_OBJECTS=()
mkdir -p "$OUT/engine"
for source in "$ENGINE_DIR"/*.c; do
    object="$OUT/engine/$(basename "${source%.c}").o"
    compile "$source" "$object" || sce_gate_fail "the engine's $source does not compile for the target with D3's flags"
    ENGINE_OBJECTS+=("$object")
done
(( ${#ENGINE_OBJECTS[@]} > 0 )) || sce_gate_fail "$ENGINE_DIR holds no unit of the engine"
ENGINE_ARCHIVE="$OUT/engine/libsce_c_engine.a"
arm-none-eabi-ar rcs "$ENGINE_ARCHIVE" "${ENGINE_OBJECTS[@]}" || sce_gate_fail "the engine's archive could not be written"

# The engine's units an image links, as objects of $OUT/engine: the members of
# the archive its map file names.
engine_members() {
    local map="$1"
    grep -o 'libsce_c_engine\.a([^)]*)' "$map" | sed 's/^libsce_c_engine\.a(//; s/)$//' | sort -u |
        while read -r member; do printf '%s\n' "$OUT/engine/$member"; done
}

# Link the image `$1` with its map `$2` from the objects that follow, the
# board's and the engine's archive; the log is `$3`.
link_image() {
    local elf="$1" map="$2" log="$3"
    shift 3
    arm-none-eabi-gcc "${CFLAGS[@]}" -nostdlib -T "$MCU_DIR/mps2_an386.ld" -Wl,-Map="$map" -o "$elf" \
        "$@" "${BOARD_OBJECTS[@]}" "$ENGINE_ARCHIVE" -lgcc >"$log" 2>&1
}

{
    printf '# The C11 MCU gate (docs/adr/0110, D3)\n\n'
    printf -- '- Board: QEMU `%s` (Cortex-M4 with FPv4-SP), semihosting\n' "$BOARD"
    printf -- '- Compiler: %s\n' "$GCC_VERSION"
    printf -- '- Emulator: %s\n' "$QEMU_VERSION"
    printf -- '- Flags: `%s`\n' "${CFLAGS[*]}"
    printf -- '- Link: `-nostdlib -T %s/mps2_an386.ld -lgcc`, with the board'"'"'s startup, memory functions and seams\n' "$MCU_DIR"
    if [[ -n "${TOLERANCE_BYTES:-}" ]]; then
        printf -- '- Budget: `%s` (measured with: %s)\n\n' "$BUDGET" "${MEASURED_WITH:-unnamed}"
    else
        printf -- '- Budget: `%s` (unmeasured; to be measured with: %s)\n\n' "$BUDGET" "${MEASURED_WITH:-unnamed}"
    fi
    printf '| Machine | .text | .rodata | .data | .bss | engine units (.text/.rodata) | image .text | image .rodata | image .data | image .bss | libgcc members | run |\n'
    printf '|---|---|---|---|---|---|---|---|---|---|---|---|\n'
} >"$REPORT"

# The engine, weighed once: every unit of the archive, whichever images link it.
read -r engine_text engine_rodata engine_data engine_bss < <(sections "${ENGINE_OBJECTS[@]}")
# And by unit, for the report: a machine's share names the units it links.
{
    printf '\n## The engine, by unit\n\n| unit | .text | .rodata | .data | .bss |\n|---|---|---|---|---|\n'
    for object in "${ENGINE_OBJECTS[@]}"; do
        read -r unit_text unit_rodata unit_data unit_bss < <(sections "$object")
        printf '| %s | %d | %d | %d | %d |\n' "$(basename "${object%.o}")" "$unit_text" "$unit_rodata" "$unit_data" "$unit_bss"
    done
} >"$OUT/engine/units.md"

MEASURED=()
OUT_OF_BAND=()
# What each machine was linked from, by name, for the pair (step 4).
declare -A MACHINE_OBJECTS_OF=()
declare -A PROGRAM_OBJECTS_OF=()
UNMEASURED=0
RUN_FAILED=()

# Hold the budget's figure `$1`, measured as `$2`: unmeasured while the budget
# holds none, out of its band when it moved past the tolerance either way.
hold_figure() {
    local var="$1" got="$2" want
    MEASURED+=("${var}=${got}")
    want="${!var:-}"
    if [[ -z "$want" || -z "${TOLERANCE_BYTES:-}" ]]; then
        UNMEASURED=$(( UNMEASURED + 1 ))
        return
    fi
    if (( got > want + TOLERANCE_BYTES || got < want - TOLERANCE_BYTES )); then
        OUT_OF_BAND+=("$var is $got, budget $want (band $(( want - TOLERANCE_BYTES ))..$(( want + TOLERANCE_BYTES )))")
    fi
}

for entry in "${C11_MCU_SET[@]}"; do
    IFS='|' read -r name kind document driver <<<"$entry"
    dir="$OUT/$name"
    gen="$dir/generated"
    obj="$dir/obj"
    mkdir -p "$gen" "$obj"
    sce_gate_step "$name: generate"

    # 1. Generate, with every unit the document imports (`--with-imports`), as a
    # build generates it: a machine's header includes the header of each schema,
    # enum, union and algorithm it names. `--no-format`: the gate compiles what
    # is written, and its spelling is not what is judged.
    "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" generate -l c11 --with-imports --no-format \
        --input-root "$(dirname "$document")" --output-dir "$gen" "$document" >"$dir/generate.log" 2>&1 \
        || { cat "$dir/generate.log" >&2; sce_gate_fail "$name: the C11 generation failed"; }

    machine_objects=()
    program_objects=()
    if [[ "$kind" == machine ]]; then
        "$CODEGEN" --workspace-root "$SCE_REPO_ROOT" scenario-table --machine "$document" "$driver" \
            >"$dir/${name}_mcu_scenario.c" 2>"$dir/scenario-table.log" \
            || { cat "$dir/scenario-table.log" >&2; sce_gate_fail "$name: its scenario could not be tabled"; }
        # Every translation unit the generator wrote, but the saved-state unit: a
        # deployment that does not persist does not link it (D2), and it is the
        # one unit that may use the hosted library.
        for source in "$gen"/*.c; do
            [[ -e "$source" ]] || continue
            case "$source" in *_saved.c) continue ;; esac
            object="$obj/$(basename "${source%.c}").o"
            compile "$source" "$object" -I "$gen" \
                || sce_gate_fail "$name: $(basename "$source") does not compile for the target with D3's flags"
            machine_objects+=("$object")
        done
        (( ${#machine_objects[@]} > 0 )) || sce_gate_fail "$name: the generator wrote no translation unit into $gen"
        compile "$dir/${name}_mcu_scenario.c" "$obj/scenario.o" -I "$gen" \
            || sce_gate_fail "$name: its scenario table does not compile"
        compile "$MCU_DIR/scenario_runner.c" "$obj/scenario_runner.o" \
            || sce_gate_fail "$name: the scenario runner does not compile"
        program_objects=("$obj/scenario.o" "$obj/scenario_runner.o")
    else
        program="$obj/$(basename "${driver%.c}").o"
        compile "$driver" "$program" -I "$gen" \
            || sce_gate_fail "$name: the $kind and its program $driver do not compile for the target with D3's flags"
        machine_objects=("$program")
    fi

    # 2. Link: an undefined symbol is a call the core makes to something no
    # freestanding image has, and each one is named.
    elf="$dir/$name.elf"
    if ! link_image "$elf" "$dir/$name.map" "$dir/link.log" \
        "${machine_objects[@]}" ${program_objects[@]+"${program_objects[@]}"}; then
        undefined="$(grep -o "undefined reference to \`[^']*'" "$dir/link.log" | sed "s/undefined reference to \`//; s/'\$//" | sort -u | tr '\n' ' ' || true)"
        cat "$dir/link.log" >&2
        if [[ -n "$undefined" ]]; then
            sce_gate_fail "$name: the image does not link with no C library; undefined: $undefined"
        fi
        sce_gate_fail "$name: the image does not link"
    fi

    MACHINE_OBJECTS_OF[$name]="${machine_objects[*]}"
    PROGRAM_OBJECTS_OF[$name]="${program_objects[*]+${program_objects[*]}}"

    # 3. Weigh.
    read -r text rodata data bss < <(sections "${machine_objects[@]}")
    read -r itext irodata idata ibss < <(sections "$elf")
    mapfile -t members < <(engine_members "$dir/$name.map")
    etext=0
    erodata=0
    if (( ${#members[@]} > 0 )); then
        read -r etext erodata _ _ < <(sections "${members[@]}")
    fi
    units="$(for member in ${members[@]+"${members[@]}"}; do basename "${member%.o}"; done | tr '\n' ' ')"
    units="${units% }"
    # What its share is made of, section by section, for the report: its own
    # objects and the engine's units its image links.
    {
        printf '\n### `%s`\n\n' "$name"
        printf 'Its own objects: %d bytes of .text and .rodata. The engine'"'"'s units its image links (%s): %d.\n\n' \
            $(( text + rodata )) "${units:-none}" $(( etext + erodata ))
        printf '| bytes | section | unit |\n|---|---|---|\n'
        section_sizes "${machine_objects[@]}" ${members[@]+"${members[@]}"} |
            awk '{ printf "| %d | `%s` | %s |\n", $1, $2, $3 }'
    } >"$dir/attribution.md"
    libgcc="$(grep -o 'libgcc\.a([^)]*)' "$dir/$name.map" | sed 's/^libgcc\.a(//; s/)$//' | sort -u | tr '\n' ' ' || true)"
    key="$(printf '%s' "$name" | tr '[:lower:]' '[:upper:]')"
    hold_figure "${key}_TEXT" "$text"
    hold_figure "${key}_RODATA" "$rodata"
    hold_figure "${key}_DATA" "$data"
    hold_figure "${key}_BSS" "$bss"
    # docs/adr/0224, section 11: what a program of this machine alone pays for
    # the engine, the units its image links, each of them a unit its tables or
    # its doors name, and their .text and .rodata. Its share of the image is
    # these and its own objects, both held.
    units_var="${key}_ENGINE_UNITS"
    want_units="${!units_var:-}"
    MEASURED+=("${units_var}='${units:-none}'")
    if [[ -z "$want_units" ]]; then
        UNMEASURED=$(( UNMEASURED + 1 ))
    elif [[ "$want_units" != "${units:-none}" ]]; then
        OUT_OF_BAND+=("$name's image links the engine units ${units:-none}; $units_var names $want_units: an image links a unit only its tables or its doors name (docs/adr/0224, sections 3 and 11)")
    fi
    hold_figure "${key}_ENGINE_CODE" $(( etext + erodata ))
    share=$(( text + rodata + etext + erodata ))
    sce_gate_step "$name: .text $text .rodata $rodata .data $data .bss $bss; engine units: ${units:-none} ($etext/$erodata); share $share; image $itext/$irodata/$idata/$ibss; libgcc: ${libgcc:-none}"

    # 4. Run.
    rc=0
    timeout "$RUN_SECONDS" qemu-system-arm -M "$BOARD" -semihosting-config enable=on,target=native -nographic \
        -kernel "$elf" </dev/null >"$dir/run.log" 2>&1 || rc=$?
    case "$rc" in
        0) verdict="passed" ;;
        124) verdict="ran past ${RUN_SECONDS}s"; RUN_FAILED+=("$name: $verdict") ;;
        *) verdict="exit $rc"; RUN_FAILED+=("$name: $verdict") ;;
    esac
    sce_gate_step "$name: run $verdict"
    if (( rc != 0 )); then
        cat "$dir/run.log" >&2
    fi
    printf '| %s | %d | %d | %d | %d | %s(%d/%d) | %d | %d | %d | %d | %s | %s |\n' \
        "$name" "$text" "$rodata" "$data" "$bss" "${units:-none}" "$etext" "$erodata" "$itext" "$irodata" "$idata" "$ibss" \
        "${libgcc:-none}" "$verdict" >>"$REPORT"
done

# The engine's figures, held to the budget as a machine's are.
hold_figure SHARED_ENGINE_TEXT "$engine_text"
hold_figure SHARED_ENGINE_RODATA "$engine_rodata"
hold_figure SHARED_ENGINE_DATA "$engine_data"
hold_figure SHARED_ENGINE_BSS "$engine_bss"
sce_gate_step "the engine: .text $engine_text .rodata $engine_rodata .data $engine_data .bss $engine_bss"

# The pair (docs/adr/0224): the first machine of PAIR linked again with the
# second's objects beside it. The second is reached by no call, and the link
# keeps every section of an object it is given, so what the image grows by is
# what the second machine costs a program that already runs one: its own
# objects, and no unit of the engine, which the first already linked.
first="${PAIR[0]}"
second="${PAIR[1]}"
[[ -n "${MACHINE_OBJECTS_OF[$first]:-}" && -n "${MACHINE_OBJECTS_OF[$second]:-}" ]] \
    || sce_gate_fail "the pair ${PAIR[*]} names a machine the set does not weigh"
pair_dir="$OUT/pair"
mkdir -p "$pair_dir"
read -r -a first_objects <<<"${MACHINE_OBJECTS_OF[$first]} ${PROGRAM_OBJECTS_OF[$first]}"
read -r -a second_objects <<<"${MACHINE_OBJECTS_OF[$second]}"
if ! link_image "$pair_dir/pair.elf" "$pair_dir/pair.map" "$pair_dir/link.log" \
    "${first_objects[@]}" "${second_objects[@]}"; then
    cat "$pair_dir/link.log" >&2
    sce_gate_fail "the pair ${PAIR[*]} does not link into one image"
fi
read -r one_text one_rodata one_data one_bss < <(sections "$OUT/$first/$first.elf")
read -r two_text two_rodata two_data two_bss < <(sections "$pair_dir/pair.elf")
read -r own_text own_rodata own_data own_bss < <(sections "${second_objects[@]}")
added=$(( (two_text - one_text) + (two_rodata - one_rodata) + (two_data - one_data) + (two_bss - one_bss) ))
own=$(( own_text + own_rodata + own_data + own_bss ))
added_units="$(comm -13 <(engine_members "$OUT/$first/$first.map") <(engine_members "$pair_dir/pair.map") | tr '\n' ' ')"
sce_gate_step "pair: $second beside $first adds $added bytes; its own objects are $own bytes; engine units it adds: ${added_units:-none}"
{
    printf '\nThe pair (docs/adr/0224): `%s` linked again with `%s` beside it.\n\n' "$first" "$second"
    printf '| Image | .text | .rodata | .data | .bss |\n|---|---|---|---|---|\n'
    printf '| %s alone | %d | %d | %d | %d |\n' "$first" "$one_text" "$one_rodata" "$one_data" "$one_bss"
    printf '| %s and %s | %d | %d | %d | %d |\n' "$first" "$second" "$two_text" "$two_rodata" "$two_data" "$two_bss"
    printf '| the objects of %s | %d | %d | %d | %d |\n' "$second" "$own_text" "$own_rodata" "$own_data" "$own_bss"
    printf '\nThe second machine added %d bytes, its own objects are %d, and it added the engine units: %s.\n' \
        "$added" "$own" "${added_units:-none}"
} >>"$REPORT"
if [[ -n "$added_units" ]]; then
    PAIR_FAILED="$second beside $first linked engine units the first did not: $added_units; the pair is two machines whose tables reach the same units"
elif (( added > own + PAIR_SLACK_BYTES )); then
    PAIR_FAILED="$second beside $first adds $added bytes to the image, more than its own objects' $own and the $PAIR_SLACK_BYTES bytes of alignment: a second machine pays for more than its tables and its behaviour"
else
    PAIR_FAILED=""
fi

{
    printf '\nWhat each run wrote (its last line says how many steps and expectations held, and what it left to the host C11 lane):\n\n'
    for entry in "${C11_MCU_SET[@]}"; do
        IFS='|' read -r name _ <<<"$entry"
        printf -- '- `%s`: %s\n' "$name" "$(tr '\n' ' ' <"$OUT/$name/run.log")"
    done
    cat "$OUT/engine/units.md"
    printf '\n## What each unit of the set is made of\n'
    for entry in "${C11_MCU_SET[@]}"; do
        IFS='|' read -r name _ <<<"$entry"
        cat "$OUT/$name/attribution.md"
    done
} >>"$REPORT"
sce_gate_step "report: $REPORT"

# Every verdict is said before the gate fails on any one of them. A figure the
# budget does not hold yet must not hide one that moved out of its band: from
# 2026-12-05, when the lent map joined the set unmeasured, a figure missing
# ended the gate before any other was judged, and four machines' figures moved
# past their bands unseen (docs/adr/0224, section 11).
if (( ${#OUT_OF_BAND[@]} > 0 )); then
    printf '  [c11-mcu] %s\n' "${OUT_OF_BAND[@]}" >&2
    printf '  [c11-mcu] running %s; the budget was measured with %s\n' "$GCC_VERSION" "$MEASURED_WITH" >&2
    printf '  [c11-mcu] re-pin the budget in %s if the change is meant, and say in the commit message what the bytes bought.\n' "$BUDGET" >&2
fi
if (( UNMEASURED > 0 )); then
    printf '  [c11-mcu] the budget holds %d unmeasured figure(s); measured with %s:\n' "$UNMEASURED" "$GCC_VERSION" >&2
    printf '    %s\n' "${MEASURED[@]}" >&2
fi
FAILED=()
if [[ -n "$PAIR_FAILED" ]]; then
    FAILED+=("the pair: $PAIR_FAILED")
fi
if (( ${#RUN_FAILED[@]} > 0 )); then
    FAILED+=("on the target: ${RUN_FAILED[*]}")
fi
if (( ${#OUT_OF_BAND[@]} > 0 )); then
    FAILED+=("${#OUT_OF_BAND[@]} figure(s) of a C11 machine's cost on the target outside the budget")
fi
if (( UNMEASURED > 0 )); then
    FAILED+=("$BUDGET is unmeasured: pin the figures above, MEASURED_WITH and TOLERANCE_BYTES, and say in the commit what was measured")
fi
if (( ${#FAILED[@]} > 0 )); then
    sce_gate_fail "$(printf '%s; ' "${FAILED[@]}")"
fi
echo "c11-mcu: ${#C11_MCU_SET[@]} unit(s) linked with no C library, weighed within budget and run on $BOARD; a second machine costs its own objects"
