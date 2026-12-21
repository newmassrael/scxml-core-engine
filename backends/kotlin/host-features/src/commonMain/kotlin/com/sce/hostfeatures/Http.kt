// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package com.sce.hostfeatures

/**
 * The numbers of the named bounds of the records the host judges an exchange by, in bytes, and
 * of what a network transport reads of a response (docs/adr/0150, D1). Each record bound is one
 * the library's records name (`string[http_url=2048]`), and [httpResponseHead] one of the
 * transport no record names; a build moves each with `sce-codegen --limit name=N`, the machine
 * it writes declares each in its `<Machine>Limits` (`HTTP_URL` and its neighbours), and the
 * embedding gives the host those numbers. A value built with no argument holds the library's
 * numbers.
 */
data class NamedBounds(
    /** `http_url`: the URL a fetch sends its request to. */
    val httpUrl: Int = 2048,
    /** `http_request_headers`: the header lines of its request. */
    val httpRequestHeaders: Int = 2048,
    /** `http_request_body`: the body of its request. */
    val httpRequestBody: Int = 16384,
    /** `http_response_headers`: the header lines of the answer it gives. */
    val httpResponseHeaders: Int = 4096,
    /** `http_response_body`: the body of the answer it gives, the most a transport reads into a record. */
    val httpResponseBody: Int = 16384,
    /**
     * `http_response_head`: the most of a response's head a transport reads. No record names
     * it; the build holds `http_response_headers` to at most it.
     */
    val httpResponseHead: Int = 65536,
)

private val METHODS = listOf("GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS")

/** The methods of [METHODS] RFC 9110 section 9.2.2 does not name idempotent: a server may apply each again. */
private val NOT_IDEMPOTENT = listOf("POST", "PATCH")

/** One header field: its name and its value. */
data class HttpHeader(val name: String, val value: String)

/** What the host hands its transport: the request, its header lines already split into name and value. */
data class HttpRequest(val method: String, val url: String, val headers: List<HttpHeader>, val body: String)

/** What a transport answers: the response as it came. */
class HttpResponse(val status: Int, val headers: List<HttpHeader>, val body: ByteArray)

/** A transport that got no response: name resolution, connection, TLS, or the connection ended. */
class TransportFailure(message: String) : Exception(message)

/**
 * Carries one exchange. A response is the answer; [TransportFailure] is a transport that got
 * none; `null` is a transport that has not answered, and the host holds the exchange until it
 * is cancelled.
 */
interface Transport {
    fun exchange(request: HttpRequest): HttpResponse?
}

/** An RFC 9110 token: what a header name is made of. */
private fun isToken(name: String): Boolean =
    name.isNotEmpty() &&
        name.all { c ->
            (c in 'a'..'z') || (c in 'A'..'Z') || (c in '0'..'9') || "!#$%&'*+-.^_`|~".indexOf(c) >= 0
        }

/**
 * The header lines of a request, split into name and value, or `null` for a line that is not
 * one. Empty lines are ignored, and the value is without the spaces and tabs around it.
 */
private fun headerLines(text: String): List<HttpHeader>? {
    val headers = mutableListOf<HttpHeader>()
    for (raw in text.split('\n')) {
        val line = raw.removeSuffix("\r")
        if (line.isEmpty()) continue
        val colon = line.indexOf(':')
        if (colon < 0) return null
        val name = line.substring(0, colon)
        if (!isToken(name)) return null
        headers.add(HttpHeader(name, line.substring(colon + 1).trim { it == ' ' || it == '\t' }))
    }
    return headers
}

/** An absolute `http` or `https` URL with a host, and no ASCII space or control character (U+0000 to U+0020 and U+007F) in it. */
private fun isHttpUrl(url: String): Boolean {
    val rest = when {
        url.startsWith("http://") -> url.removePrefix("http://")
        url.startsWith("https://") -> url.removePrefix("https://")
        else -> return false
    }
    val end = rest.indexOfFirst { it == '/' || it == '?' || it == '#' }
    val authority = if (end >= 0) rest.substring(0, end) else rest
    if (authority.isEmpty() || authority.startsWith(":")) return false
    return url.none { it.code <= 0x20 || it.code == 0x7F }
}

/**
 * Whether the arguments of an exchange are ones the operation accepts: each within the named
 * bound of its field the host serves at (docs/adr/0150, D1), counted in UTF-8 bytes, a method of
 * the operation, an `http` or `https` URL and header lines.
 */
internal fun acceptable(
    method: String,
    url: String,
    headers: String,
    body: String,
    bounds: NamedBounds,
): Boolean =
    url.encodeToByteArray().size <= bounds.httpUrl &&
        headers.encodeToByteArray().size <= bounds.httpRequestHeaders &&
        body.encodeToByteArray().size <= bounds.httpRequestBody &&
        method in METHODS && isHttpUrl(url) && headerLines(headers) != null

/**
 * One exchange of `sce-host-http-fetch`, its arguments accepted. A [restarted] `POST` or
 * `PATCH` may follow one the server already applied, and the host keeps no request to tell
 * (docs/adr/0150, D6): it is not sent a second time and completes `outcome_unknown`. A
 * request of another method is sent as a first start sends it.
 */
internal fun ReferenceHost.httpFetch(
    id: String,
    method: String,
    url: String,
    headers: String,
    body: String,
    restarted: Boolean,
): Outcome {
    if (restarted && method in NOT_IDEMPOTENT) return failure("sce-host-http-fetch", "outcome_unknown")
    val response = try {
        transport.exchange(HttpRequest(method, url, headerLines(headers) ?: emptyList(), body))
    } catch (_: TransportFailure) {
        return failure("sce-host-http-fetch", "network")
    }
    if (response == null) {
        held.add(id)
        return Outcome.Hold
    }
    val joined = response.headers.joinToString("\n") { "${it.name.lowercase()}: ${it.value.trim()}" }
    // A response to HEAD has no body, whatever the transport carried.
    val payload = if (method == "HEAD") ByteArray(0) else response.body
    // docs/adr/0150, D1: the answer's record holds its fields to the bounds the build of the machine gave them.
    if (joined.encodeToByteArray().size > bounds.httpResponseHeaders || payload.size > bounds.httpResponseBody) {
        return failure("sce-host-http-fetch", "response_too_large")
    }
    val text = try {
        payload.decodeToString(throwOnInvalidSequence = true)
    } catch (_: Exception) {
        return failure("sce-host-http-fetch", "invalid_body")
    }
    return record("status" to response.status, "headers" to joined, "body" to text)
}
