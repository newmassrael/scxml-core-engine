// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0090, section 7 — saved-state format 3 holds an event's origin as one
// pair, processor then address, and its sender beside it, `null` where there is
// none. A reader takes both as they are written and refuses, naming the record,
// an origin that is neither `null` nor a whole pair, a sender that is not a
// session id, a queued event's sender beside no origin, a session's own send
// with no sender, with another pair than its sender's or naming another session
// than the one whose record holds it, and an internal act that holds either
// member. A queued event's sender is not tied to its address.
// A format-2 send that stored no origin is the send of the session holding it,
// and a format-1 or format-2 send whose stored origin reads as no session id, an
// XML Nmtoken, is refused: the SCXML prefix alone is one such origin.
// A text of any other format is refused by its `format` alone. A format-1 text,
// which has no place for the pair, is written back as format 1.
//
// The shared instances and the format-2 reading fixtures are held by
// `com.sce.integration.StaticDatamodelTest`; these are the texts no run writes.

package com.sce.runtime

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class SavedOriginTest {

    private val scxml = IoProcessors.SCXML_PROCESSOR

    /** The SCXML processor's pair for the session [id], as format 3 writes it. */
    private fun pair(id: String): String =
        """{"processor":"$scxml","address":"${IoProcessors.scxmlLocation(id)}"}"""

    /** A host's own pair, which names no session. */
    private val host = """{"processor":"x-sce-host","address":"motor"}"""

    /**
     * A tree of the one session `root` in the format this runtime writes, whose
     * events hold their origin as format 3 does, waiting [pending] and holding
     * [external] in its queue.
     */
    private fun tree(
        pending: List<String> = emptyList(),
        external: List<String> = emptyList(),
        invokes: List<String> = emptyList(),
    ): String =
        """{"format":5,"shape":"s","sessionid":"root","configuration":["s"],"current":"s","variables":{},""" +
            "\"history\":{},\"pending\":[${pending.joinToString(",")}]," +
            "\"invokes\":[${invokes.joinToString(",")}],\"invokestarts\":{}," +
            "\"hostinvokes\":[],\"hostinvokestarts\":{},\"hostinvoketoken\":\"0\",\"sendseq\":\"0\"," +
            "\"external\":[${external.joinToString(",")}]}"

    /** The id of the one child session [child] runs under `root`. */
    private val kid = "root.s.1.kid"

    /** A running child of `root`, the session [kid], waiting [pending]. */
    private fun child(pending: List<String>): String =
        """{"id":"kid","start":"1","invokeid":"s.1.kid","document":"kid","session":{"shape":"s",""" +
            "\"sessionid\":\"$kid\",\"configuration\":[\"s\"],\"current\":\"s\",\"variables\":{},\"history\":{}," +
            "\"pending\":[${pending.joinToString(",")}],\"invokes\":[],\"invokestarts\":{},\"hostinvokes\":[]," +
            "\"hostinvokestarts\":{},\"hostinvoketoken\":\"0\",\"sendseq\":\"0\",\"external\":[]}}"

    /** A queued event whose `origin` and `sender` are the JSON texts [origin] and [sender]. */
    private fun event(origin: String, sender: String, name: String = "ping"): String =
        """{"name":"$name","data":"","type":"external","sendid":"","origin":$origin,"sender":$sender,""" +
            "\"invokeid\":\"\",\"hostinvoketoken\":null}"

    /** A waiting send of [act] whose `origin` and `sender` are the JSON texts [origin] and [sender]. */
    private fun send(act: String, origin: String, sender: String): String =
        """{"due":"1700000001000","act":"$act","event":"ping","data":"","sendid":"s","origin":$origin,""" +
            "\"sender\":$sender}"

    private fun refusal(text: String): String =
        assertFailsWith<StateRefusal> { SavedState.fromJson(text) }.message ?: ""

    @Test
    fun `a format-3 text is read as it is written and written back byte for byte`() {
        val text = tree(
            pending = listOf(
                send("raise", pair("root"), "\"root\""),
                send("internal", "null", "null"),
                send("parent", pair("root"), "\"root\""),
            ),
            external = listOf(
                event(pair("peer:1"), "\"peer:1\"", "answer"),
                event(host, "null", "rest"),
                // An SCXML pair at an address that names no session has no sender.
                event("""{"processor":"$scxml","address":"mesh://ecu"}""", "null", "arm"),
                event("null", "null", "swap"),
            ),
        )
        val saved = SavedState.fromJson(text)
        assertEquals(SavedState.FORMAT_5, saved.format)
        assertEquals(
            listOf(
                IoProcessors.scxmlOrigin("peer:1") to "peer:1",
                EventOrigin("x-sce-host", "motor") to null,
                EventOrigin(scxml, "mesh://ecu") to null,
                null to null,
            ),
            saved.external.map { it.origin to it.sender },
        )
        assertEquals(
            listOf(
                SavedAct.Raise("ping", "", "s", "root"),
                SavedAct.Internal("ping", "", "s"),
                SavedAct.Parent("ping", "", "s", "root"),
            ),
            saved.pending.map { it.act },
        )
        assertEquals(text, saved.toJson())
        // The pair is written processor first, and the reserved `:` of an id is
        // percent-encoded in its address.
        assertTrue(
            text.contains(""""origin":{"processor":"$scxml","address":"sce://scxml/peer%3A1"},"sender":"peer:1""""),
            text,
        )
    }

    @Test
    fun `an origin that is neither null nor a whole pair is refused naming its record`() {
        val cases = listOf(
            "\"motor\"" to "'external[0].origin' is neither null nor an origin",
            "[]" to "'external[0].origin' is neither null nor an origin",
            """{"processor":"x-sce-host"}""" to "'external[0].origin' has no 'address'",
            """{"address":"motor"}""" to "'external[0].origin' has no 'processor'",
            """{"processor":"","address":"motor"}""" to "'external[0].origin.processor' is empty",
            """{"processor":"x-sce-host","address":""}""" to "'external[0].origin.address' is empty",
            """{"processor":7,"address":"motor"}""" to "'external[0].origin.processor' is not a text",
            """{"processor":"x-sce-host","address":"motor","port":"1"}""" to "'external[0].origin' holds 'port'",
        )
        for ((origin, reason) in cases) {
            val message = refusal(tree(external = listOf(event(origin, "null"))))
            assertTrue(message.contains(reason), "$origin: $message")
        }
    }

    @Test
    fun `a sender that is not a session id or stands beside no origin is refused naming its record`() {
        val cases = listOf(
            Triple(pair("root"), "5", "'external[0].sender' is neither a text nor null"),
            Triple(pair("a b"), "\"a b\"", "'external[0].sender' (a b) is not a session id"),
            // A session that sends an event always has a reply address.
            Triple("null", "\"root\"", "'external[0]' names the sender 'root' beside no origin"),
        )
        for ((origin, sender, reason) in cases) {
            val message = refusal(tree(external = listOf(event(origin, sender))))
            assertTrue(message.contains(reason), "$origin, $sender: $message")
        }
    }

    @Test
    fun `a queued event's sender is read apart from its reply address`() {
        // A remote child's event names the child as its sender and its Mesh
        // endpoint as the address; any pair stands beside a sender.
        val endpoint = """{"processor":"$scxml","address":"mesh://dev/machine/root.kid"}"""
        val text = tree(
            external = listOf(
                event(endpoint, "\"root.kid\"", "answer"),
                event(pair("other"), "\"root.kid\"", "report"),
                event(host, "\"motor\"", "rest"),
            ),
        )
        val saved = SavedState.fromJson(text)
        assertEquals(
            listOf(
                EventOrigin(scxml, "mesh://dev/machine/root.kid") to "root.kid",
                IoProcessors.scxmlOrigin("other") to "root.kid",
                EventOrigin("x-sce-host", "motor") to "motor",
            ),
            saved.external.map { it.origin to it.sender },
        )
        assertEquals(text, saved.toJson())
    }

    @Test
    fun `a format-2 waiting send that stored no origin is the send of the session that holds it`() {
        val text = tree(
            pending = listOf(
                """{"due":"1700000001000","act":"raise","event":"ping","data":"","sendid":"r","origin":""}""",
                """{"due":"1700000002000","act":"parent","event":"ping","data":"","sendid":"p","origin":""}""",
            ),
        ).replace("{\"format\":5,", "{\"format\":2,")
        val saved = SavedState.fromJson(text)
        assertEquals(
            listOf(SavedAct.Raise("ping", "", "r", "root"), SavedAct.Parent("ping", "", "p", "root")),
            saved.pending.map { it.act },
        )
        // Written back as format 5 with the session's pair, which reads again.
        val written = saved.toJson()
        assertTrue(written.contains("\"sendid\":\"r\",\"origin\":${pair("root")},\"sender\":\"root\""), written)
        assertEquals(saved, SavedState.fromJson(written))
    }

    @Test
    fun `a record of format 3 that leaves out the origin or the sender is refused`() {
        val noOrigin = event("null", "null").replace("\"origin\":null,", "")
        assertTrue(refusal(tree(external = listOf(noOrigin))).contains("'external[0]' has no 'origin'"))
        val noSender = event("null", "null").replace("\"sender\":null,", "")
        assertTrue(refusal(tree(external = listOf(noSender))).contains("'external[0]' has no 'sender'"))
        val internal = send("internal", "null", "null").replace(",\"sender\":null", "")
        assertTrue(refusal(tree(pending = listOf(internal))).contains("'pending[0]' has no 'sender'"))
    }

    @Test
    fun `a session's own waiting send names its sender, and an internal one names neither`() {
        val cases = listOf(
            send("raise", "null", "null") to "'pending[0]' is a raise act with no sender",
            send("parent", "null", "null") to "'pending[0]' is a parent act with no sender",
            send("raise", host, "null") to "'pending[0]' is a raise act with no sender",
            send("raise", pair("other"), "\"root\"") to
                "'pending[0]' is a raise act whose origin is not the SCXML pair of its sender 'root'",
            send("parent", host, "\"root\"") to
                "'pending[0]' is a parent act whose origin is not the SCXML pair of its sender 'root'",
            send("internal", pair("root"), "null") to "'pending[0]' is an internal act and holds an origin or a sender",
            send("internal", "null", "\"root\"") to "'pending[0]' is an internal act and holds an origin or a sender",
            send("internal", pair("root"), "\"root\"") to "'pending[0]' is an internal act",
        )
        for ((act, reason) in cases) {
            val message = refusal(tree(pending = listOf(act)))
            assertTrue(message.contains(reason), "$act: $message")
        }
    }

    @Test
    fun `a session's own waiting send names the session whose record holds it`() {
        // At the root and in a child: each session's act is its own send.
        val own = tree(
            pending = listOf(send("raise", pair("root"), "\"root\"")),
            invokes = listOf(child(listOf(send("parent", pair(kid), "\"$kid\"")))),
        )
        assertEquals(own, SavedState.fromJson(own).toJson())
        val atRoot = refusal(tree(pending = listOf(send("raise", pair("y"), "\"y\""))))
        assertTrue(
            atRoot.contains("'pending[0].sender' is 'y', and this session is 'root': a raise act is this session's own send"),
            atRoot,
        )
        // A child's act that names its parent is refused, naming the child's path.
        val inChild = refusal(
            tree(invokes = listOf(child(listOf(send("parent", pair("root"), "\"root\""))))),
        )
        assertTrue(inChild.contains("invokes[0].session"), inChild)
        assertTrue(
            inChild.contains("'pending[0].sender' is 'root', and this session is '$kid': a parent act"),
            inChild,
        )
    }

    @Test
    fun `a stored waiting send origin that names no session is refused, and a queued one is not`() {
        val prefix = IoProcessors.SCXML_LOCATION_PREFIX
        fun raise(origin: String): String =
            """{"due":"1700000001000","act":"raise","event":"ping","data":"","sendid":"r","origin":"$origin"}"""
        // Format 2, at the root of a tree, and format 1: a stored origin that is not
        // empty is read as a sender, and one that reads as no session id is refused
        // in either. The prefix alone reads as itself, another processor's address
        // as itself, and `a%20b` decodes to `a b`: none is an XML Nmtoken.
        fun format2(origin: String): String =
            tree(pending = listOf(raise(origin))).replace("{\"format\":5,", "{\"format\":2,")
        fun format1(origin: String): String =
            """{"format":1,"shape":"s","configuration":["s"],"current":"s","variables":{},""" +
                "\"history\":{},\"pending\":[${raise(origin)}],\"invokes\":[],\"hostinvokes\":[]," +
                "\"hostinvoketoken\":\"0\",\"sendseq\":\"0\",\"external\":[]}"
        for (origin in listOf(prefix, "mesh://elsewhere", "sce://scxml/a%20b")) {
            for (text in listOf(format2(origin), format1(origin))) {
                assertEquals(
                    "'pending[0].origin' is '$origin', which names no session: a raise act is a session's own " +
                        "send, and its stored origin is that session's id or its SCXML location",
                    refusal(text),
                )
            }
        }
        // The refusal names the kind of act.
        val parent = tree(
            pending = listOf(
                """{"due":"1700000001000","act":"parent","event":"ping","data":"","sendid":"p",""" +
                    """"origin":"mesh://elsewhere"}""",
            ),
        ).replace("{\"format\":5,", "{\"format\":2,")
        val refusedParent = refusal(parent)
        assertTrue(
            refusedParent.contains("which names no session: a parent act is a session's own send"),
            refusedParent,
        )
        // A neighbour that names a session is read as its sender: the id, or the id
        // its SCXML location names, decoded.
        for (origin in listOf("peer:1", "sce://scxml/peer%3A1")) {
            for (text in listOf(format2(origin), format1(origin))) {
                assertEquals(
                    listOf(SavedAct.Raise("ping", "", "r", "peer:1")),
                    SavedState.fromJson(text).pending.map { it.act },
                )
            }
        }
        // A queued event that stored the prefix alone is the pair as saved, with no sender.
        val queued = """{"name":"go","data":"","type":"external","sendid":"","origin":"$prefix",""" +
            "\"origintype\":\"$scxml\",\"invokeid\":\"\",\"hostinvoketoken\":null}"
        val read = SavedState.fromJson(tree(external = listOf(queued)).replace("{\"format\":5,", "{\"format\":2,"))
        assertEquals(listOf(EventOrigin(scxml, prefix) to null), read.external.map { it.origin to it.sender })
    }

    @Test
    fun `a text of another format is refused by its format before anything it holds`() {
        assertEquals(
            "the saved state is format 6, and this runtime reads formats 1, 2, 3, 4 and 5",
            refusal("""{"format":6}"""),
        )
        assertEquals(
            "the saved state is format 0, and this runtime reads formats 1, 2, 3, 4 and 5",
            refusal("""{"format":0,"shape":7}"""),
        )
        assertEquals(
            "the saved state is format \"3\", and this runtime reads formats 1, 2, 3, 4 and 5",
            refusal("""{"format":"3"}"""),
        )
    }

    /**
     * docs/adr/0150, D6: the root of a format-5 tree holds its incarnation right
     * after its id, read with every session of the tree and written once, at the
     * root; a tree of an earlier format holds none and is written without one;
     * and a text that holds one where no writer writes it is refused.
     */
    @Test
    fun `a root's incarnation is read with every session and written once`() {
        val incarnation = "000102030405060708090a0b0c0d0e0f"
        val text = tree(invokes = listOf(child(emptyList())))
            .replace("\"sessionid\":\"root\",", "\"sessionid\":\"root\",\"incarnation\":\"$incarnation\",")
        val saved = SavedState.fromJson(text)
        assertEquals(incarnation, saved.incarnation?.text)
        val child = (saved.invokes as SavedInvokes.Resumed).children.single()
        assertEquals(saved.incarnation, child.session.incarnation, "a child is read with its root's")
        assertEquals(text, saved.toJson())

        val earlier = tree(invokes = listOf(child(emptyList()))).replace("{\"format\":5,", "{\"format\":4,")
        val read = SavedState.fromJson(earlier)
        assertEquals(null, read.incarnation)
        assertEquals(tree(invokes = listOf(child(emptyList()))), read.toJson())

        assertTrue(
            refusal(text.replace("{\"format\":5,", "{\"format\":4,"))
                .contains("is format 4 and holds an 'incarnation'"),
        )
        assertTrue(
            refusal(text.replace(incarnation, incarnation.uppercase())).contains("is not 16 bytes"),
        )
        assertTrue(
            refusal(text.replace("\"$incarnation\"", "7")).contains("'incarnation' is not a text"),
        )
        assertTrue(
            refusal(
                text.replace(
                    "\"session\":{\"shape\":\"s\",",
                    "\"session\":{\"incarnation\":\"$incarnation\",\"shape\":\"s\",",
                ),
            ).contains("'invokes[0].session' holds an incarnation, which only the root of a tree does"),
        )
    }

    /**
     * docs/adr/0107, D4: a format-3 host-run invocation is read as the first
     * start of its `<invoke>` and counted so, and written back as format 5 with
     * the number after its id and the count after `hostinvokes`; a format-4 text
     * keeps each start number and each count, one of an `<invoke>` not running
     * among them, as written.
     */
    @Test
    fun `a host invocation's start number is read and written back`() {
        val host = """{"type":"x-host","id":"h","src":"","params":{},"data":"","content":"","due":null}"""
        val format3 = tree()
            .replace("{\"format\":5,", "{\"format\":3,")
            .replace("\"hostinvokestarts\":{},", "")
            .replace("\"hostinvokes\":[]", "\"hostinvokes\":[$host]")
        val saved = SavedState.fromJson(format3)
        assertEquals(1L, saved.hostInvokes.single().start)
        assertEquals(1L, saved.hostInvokeStart("h"))
        val want = tree()
            .replace("\"hostinvokes\":[]", "\"hostinvokes\":[${host.replace("\"id\":\"h\",", "\"id\":\"h\",\"start\":\"1\",")}]")
            .replace("\"hostinvokestarts\":{}", "\"hostinvokestarts\":{\"h\":\"1\"}")
        assertEquals(want, saved.toJson())

        val format4 = want
            .replace("\"start\":\"1\"", "\"start\":\"3\"")
            .replace("\"hostinvokestarts\":{\"h\":\"1\"}", "\"hostinvokestarts\":{\"done\":\"2\",\"h\":\"3\"}")
        val again = SavedState.fromJson(format4)
        assertEquals(3L, again.hostInvokes.single().start)
        assertEquals(mapOf("done" to 2L, "h" to 3L), again.hostInvokeStarts)
        assertEquals(format4, again.toJson())
        assertTrue(refusal(format4.replace("\"start\":\"3\",", "")).contains("'hostinvokes[0]' has no 'start'"))
        assertTrue(
            refusal(format4.replace("\"hostinvokestarts\":{\"done\":\"2\",\"h\":\"3\"},", ""))
                .contains("has no 'hostinvokestarts'"),
        )
    }

    @Test
    fun `a format-1 text is written back as format 1, each origin as format 2 wrote it`() {
        val text = """{"format":1,"shape":"s","configuration":["s"],"current":"s","variables":{},"history":{},""" +
            "\"pending\":[" +
            "{\"due\":\"1700000001000\",\"act\":\"internal\",\"event\":\"ping\",\"data\":\"\",\"sendid\":\"i\",\"origin\":\"\"}," +
            "{\"due\":\"1700000002000\",\"act\":\"raise\",\"event\":\"ping\",\"data\":\"\",\"sendid\":\"r\",\"origin\":\"root\"}," +
            "{\"due\":\"1700000003000\",\"act\":\"raise\",\"event\":\"ping\",\"data\":\"\",\"sendid\":\"q\",\"origin\":\"\"}" +
            "],\"invokes\":[],\"hostinvokes\":[],\"hostinvoketoken\":\"0\",\"sendseq\":\"0\",\"external\":[" +
            """{"name":"ping","data":"","type":"external","sendid":"","origin":"kid","origintype":"$scxml",""" +
            "\"invokeid\":\"\",\"hostinvoketoken\":null}," +
            """{"name":"ping","data":"","type":"external","sendid":"","origin":"motor","origintype":"x-sce-host",""" +
            "\"invokeid\":\"\",\"hostinvoketoken\":null}," +
            """{"name":"ping","data":"","type":"external","sendid":"","origin":"","origintype":"",""" +
            "\"invokeid\":\"\",\"hostinvoketoken\":null}]}"
        val saved = SavedState.fromJson(text)
        assertEquals(SavedState.FORMAT_1, saved.format)
        assertEquals(
            listOf(
                IoProcessors.scxmlOrigin("kid") to "kid",
                EventOrigin("x-sce-host", "motor") to null,
                null to null,
            ),
            saved.external.map { it.origin to it.sender },
        )
        assertEquals(
            listOf(
                SavedAct.Internal("ping", "", "i"),
                SavedAct.Raise("ping", "", "r", "root"),
                SavedAct.Raise("ping", "", "q", null),
            ),
            saved.pending.map { it.act },
        )
        assertEquals(text, saved.toJson())
        // An internal act's stored origin is not read: the event it delivers is an
        // internal one, which names no sender, so it is written back empty.
        val stamped = text.replace("\"sendid\":\"i\",\"origin\":\"\"", "\"sendid\":\"i\",\"origin\":\"root\"")
        assertEquals(text, SavedState.fromJson(stamped).toJson())
    }
}
