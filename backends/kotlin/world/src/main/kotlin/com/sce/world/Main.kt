// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The entry point of the step server: `--machine <name>`, and the identity of the root
// the machine is, `--session-id <id>` and `--incarnation <32 hexadecimal digits>`, then one
// request per line of stdin and one reply per line of stdout, until `shutdown` or the end
// of stdin.
//
// The identity is the world's to give and is refused when it is missing: a machine given
// none draws both, and what it saves would then differ from run to run, where a world's run
// is a function of its seed (docs/adr/0150, the amendment of 2026-12-21, item 2).

package com.sce.world

import com.sce.runtime.Incarnation
import java.io.BufferedReader
import java.io.FileDescriptor
import java.io.FileOutputStream
import java.io.InputStreamReader
import java.io.PrintStream
import kotlin.system.exitProcess

fun main(args: Array<String>) {
    val name = argument(args, "--machine") ?: usage("no machine is named")
    val create = hostableMachines[name] ?: run {
        System.err.println("no machine named `$name` is hosted here: ${hostableMachines.keys.sorted().joinToString()}")
        exitProcess(2)
    }
    val sessionId = argument(args, "--session-id") ?: usage("the machine's session is given no id")
    val incarnation =
        (argument(args, "--incarnation") ?: usage("the machine's session is given no incarnation"))
            .let { Incarnation.ofText(it) ?: usage("`$it` spells no incarnation") }
    // The protocol owns stdout. Anything else that prints, a runtime's diagnostic or a
    // machine's own output, goes to stderr, which the world shows when a run fails; a
    // stray line on stdout would be read as a reply and fail the run for the wrong reason.
    val protocol = PrintStream(FileOutputStream(FileDescriptor.out), false, Charsets.UTF_8)
    System.setOut(System.err)
    val input = BufferedReader(InputStreamReader(System.`in`, Charsets.UTF_8))
    val lines =
        object : Lines {
            override fun say(line: String) {
                protocol.print(line)
                protocol.print('\n')
                protocol.flush()
            }

            override fun hear(): String? = input.readLine()
        }

    val server = StepServer(name, lines) { create(sessionId, incarnation) }
    try {
        while (!server.stopped) {
            // The end of stdin is the world going away without a word: leave quietly.
            val line = lines.hear() ?: break
            lines.say(server.handle(line))
        }
    } finally {
        server.close()
    }
}

/** What follows [name] among [args], or `null` when it is not there. */
private fun argument(args: Array<String>, name: String): String? {
    val at = args.indexOf(name)
    return if (at >= 0) args.getOrNull(at + 1) else null
}

/** Say what is wrong with the arguments and what they are, and end. */
private fun usage(wrong: String): Nothing {
    System.err.println(
        "$wrong; usage: --machine <name> --session-id <id> --incarnation <32 lowercase hexadecimal digits>, " +
            "the name one of ${hostableMachines.keys.sorted().joinToString()}",
    )
    exitProcess(2)
}
