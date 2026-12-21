// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package hostfeatures

import (
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strconv"
	"strings"
	"testing"

	sce "github.com/newmassrael/sce-go-runtime"
)

type unreachable struct{}

func (unreachable) Exchange(HTTPRequest) (*HTTPResponse, error) { return nil, http.ErrAbortHandler }

func decode(t *testing.T, outcome Outcome) map[string]any {
	t.Helper()
	if outcome.Kind != Done {
		t.Fatalf("the host did not complete: %+v", outcome)
	}
	var fields map[string]any
	if err := json.Unmarshal([]byte(outcome.Data), &fields); err != nil {
		t.Fatalf("a result is JSON: %v", err)
	}
	return fields
}

// startNumber numbers the starts start makes, so no two of them are one
// invocation asked twice.
var startNumber uint64

func start(t *testing.T, h *ReferenceHost, operation string, params Params) Outcome {
	t.Helper()
	startNumber++
	outcome, served := h.Start(operation, Invocation{SessionID: "session", ID: "id", Start: startNumber}, params)
	if !served {
		t.Fatalf("%s is a standard type and was not served", operation)
	}
	return outcome
}

// startAs starts operation as invocation, which a test names to ask it twice.
func startAs(t *testing.T, h *ReferenceHost, operation string, invocation Invocation, params Params) Outcome {
	t.Helper()
	outcome, served := h.Start(operation, invocation, params)
	if !served {
		t.Fatalf("%s is a standard type and was not served", operation)
	}
	return outcome
}

// docs/adr/0107, D4: a put-if started again under the identity it had is
// answered with its first result and writes nothing, and a start of another
// number, of another session, of another incarnation of its session's root
// (docs/adr/0150, D6) or of another `<invoke>` is an operation of its own.
func TestAPutIfRepeatedUnderItsIdentityIsAnsweredWithItsFirstResult(t *testing.T) {
	h := NewReferenceHost(NewScriptedClock(), unreachable{})
	incarnation := sce.Incarnation{1}
	first := Invocation{SessionID: "s1", Incarnation: &incarnation, ID: "putif", Start: 1}
	wrote := startAs(t, h, "sce-host-kv-put-if", first, Params{"key": "k", "value": "a", "expected_version": "0"})
	if fields := decode(t, wrote); fields["written"] != true || fields["version"] != "1" {
		t.Fatalf("the first put-if answered %v", fields)
	}
	// The repeat finds the key at version 1, which would answer written false; it
	// is answered as the first start was, and the store is as it was.
	// The incarnation is the same one held elsewhere: an identity is its value.
	repeat := first
	sameIncarnation := incarnation
	repeat.Incarnation = &sameIncarnation
	again := startAs(t, h, "sce-host-kv-put-if", repeat, Params{"key": "k", "value": "a", "expected_version": "0"})
	if again != wrote {
		t.Fatalf("the repeat answered %+v, the first %+v", again, wrote)
	}
	if entries := h.StoreEntries(); len(entries) != 1 || entries[0] != [2]string{"k", "a"} {
		t.Fatalf("the store holds %v", entries)
	}
	// Each of these is a new identity, judged against the store as it is.
	another := sce.Incarnation{2}
	for _, other := range []Invocation{
		{SessionID: "s1", Incarnation: &incarnation, ID: "putif", Start: 2},
		{SessionID: "s2", Incarnation: &incarnation, ID: "putif", Start: 1},
		{SessionID: "s1", Incarnation: &incarnation, ID: "other", Start: 1},
		{SessionID: "s1", Incarnation: &another, ID: "putif", Start: 1},
		{SessionID: "s1", ID: "putif", Start: 1},
	} {
		lost := decode(t, startAs(t, h, "sce-host-kv-put-if", other,
			Params{"key": "k", "value": "b", "expected_version": "0"}))
		if lost["written"] != false || lost["version"] != "1" {
			t.Errorf("%+v answered %v", other, lost)
		}
	}
	// The host was told every start, the repeat among them, with its identity.
	starts := h.TakeStarts()
	if len(starts) != 7 || starts[1].SessionID != "s1" || starts[1].ID != "putif" || starts[1].Number != 1 {
		t.Fatalf("the starts are %+v", starts)
	}
}

// A refusal is no result: a put-if refused and asked again under the same
// identity is judged again, and a failure is a result the repeat answers.
func TestAPutIfKeepsItsFailureAndNotItsRefusal(t *testing.T) {
	h := NewReferenceHost(NewScriptedClock(), unreachable{})
	refused := Invocation{SessionID: "s1", ID: "putif", Start: 1}
	for i := 0; i < 2; i++ {
		if got := startAs(t, h, "sce-host-kv-put-if", refused,
			Params{"key": "", "value": "a", "expected_version": "0"}); got.Kind != Refuse {
			t.Fatalf("an empty key was %+v", got)
		}
	}
	h.SetQuota(0)
	failed := Invocation{SessionID: "s1", ID: "putif", Start: 2}
	first := startAs(t, h, "sce-host-kv-put-if", failed, Params{"key": "k", "value": "a", "expected_version": "0"})
	if fields := decode(t, first); fields["error"] != "quota_exceeded" {
		t.Fatalf("over the quota answered %v", fields)
	}
	h.SetQuota(8)
	if again := startAs(t, h, "sce-host-kv-put-if", failed,
		Params{"key": "k", "value": "a", "expected_version": "0"}); again != first {
		t.Fatalf("the repeat answered %+v, the failure was %+v", again, first)
	}
	if entries := h.StoreEntries(); len(entries) != 0 {
		t.Fatalf("the store holds %v", entries)
	}
}

// The system clock's monotonic reading never goes below one already answered, and
// its UTC reading is the wall clock.
func TestTheSystemClockAnswersAMonotonicReadingThatDoesNotDecrease(t *testing.T) {
	h := NewReferenceHost(NewSystemClock(), unreachable{})
	last := int64(-1)
	for i := 0; i < 50; i++ {
		fields := decode(t, start(t, h, "sce-host-clock-now", Params{}))
		mono, err := strconv.ParseInt(fields["monotonic_ms"].(string), 10, 64)
		if err != nil {
			t.Fatal(err)
		}
		if mono < last {
			t.Fatalf("the monotonic reading went from %d to %d", last, mono)
		}
		last = mono
	}
	zone := decode(t, start(t, h, "sce-host-clock-zone", Params{}))
	if zone["error"] != "" {
		t.Fatalf("the system zone failed: %v", zone)
	}
}

// A type that is not a standard host feature is not served.
func TestAnOperationOutsideTheStandardSetIsNotServed(t *testing.T) {
	h := NewReferenceHost(NewScriptedClock(), unreachable{})
	if _, served := h.Start("x-app-host", Invocation{SessionID: "session", ID: "id", Start: 1}, Params{}); served {
		t.Fatal("a type the specification does not define was served")
	}
}

// Keys are ordered by their UTF-8 bytes.
func TestKeysAreOrderedByTheirUtf8Bytes(t *testing.T) {
	h := NewReferenceHost(NewScriptedClock(), unreachable{})
	for _, key := range []string{"\U0001F600", "～"} {
		start(t, h, "sce-host-kv-put", Params{"key": key, "value": "v"})
	}
	fields := decode(t, start(t, h, "sce-host-kv-next-key", Params{"after": "", "prefix": ""}))
	if fields["key"] != "～" {
		t.Fatalf("the first key was %q", fields["key"])
	}
}

// A key that holds U+0000 is refused, as an empty one is.
func TestAKeyWithANulIsRefused(t *testing.T) {
	h := NewReferenceHost(NewScriptedClock(), unreachable{})
	if got := start(t, h, "sce-host-kv-get", Params{"key": "a\x00b"}); got.Kind != Refuse {
		t.Fatalf("a key with U+0000 was %+v", got)
	}
}

// A put-if is refused for a key with U+0000 as a get is, and writes nothing.
func TestAPutIfWithANulInItsKeyIsRefused(t *testing.T) {
	h := NewReferenceHost(NewScriptedClock(), unreachable{})
	params := Params{"key": "a\x00b", "value": "v", "expected_version": "0"}
	if got := start(t, h, "sce-host-kv-put-if", params); got.Kind != Refuse {
		t.Fatalf("a put-if of a key with U+0000 was %+v", got)
	}
	if entries := h.StoreEntries(); len(entries) != 0 {
		t.Fatalf("a refused put-if wrote %v", entries)
	}
}

// The transport over the standard library's client: a local server answers, the
// host carries the request's headers and body to it, follows no redirect, and
// gives the response's fields in a fixed order.
func TestTheNetTransportCarriesAnExchangeToALocalServer(t *testing.T) {
	var seen *http.Request
	var seenBody strings.Builder
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		seen = r
		buf := make([]byte, 64)
		for {
			n, err := r.Body.Read(buf)
			seenBody.Write(buf[:n])
			if err != nil {
				break
			}
		}
		switch r.URL.Path {
		case "/moved":
			w.Header().Set("Location", "/elsewhere")
			w.WriteHeader(http.StatusMovedPermanently)
		case "/missing":
			http.NotFound(w, r)
		default:
			w.Header().Set("X-Reply", "yes")
			w.WriteHeader(http.StatusCreated)
			_, _ = w.Write([]byte("made"))
		}
	}))
	defer server.Close()
	h := NewReferenceHost(NewScriptedClock(), NewNetTransport())

	fields := decode(t, start(t, h, "sce-host-http-fetch", Params{
		"method": "POST", "url": server.URL + "/items", "headers": "X-Trace: 7\nContent-Type: text/plain", "body": "payload",
	}))
	if fields["error"] != "" || fields["status"] != float64(201) || fields["body"] != "made" {
		t.Fatalf("the exchange was %v", fields)
	}
	if !strings.Contains(fields["headers"].(string), "x-reply: yes") {
		t.Fatalf("the response's fields were %q", fields["headers"])
	}
	if seen.Header.Get("X-Trace") != "7" || seenBody.String() != "payload" || seen.Method != "POST" {
		t.Fatalf("the server saw %v %q", seen.Header, seenBody.String())
	}

	moved := decode(t, start(t, h, "sce-host-http-fetch", Params{"method": "GET", "url": server.URL + "/moved", "headers": "", "body": ""}))
	if moved["status"] != float64(301) || !strings.Contains(moved["headers"].(string), "location: /elsewhere") {
		t.Fatalf("a redirect was followed or lost: %v", moved)
	}
	missing := decode(t, start(t, h, "sce-host-http-fetch", Params{"method": "GET", "url": server.URL + "/missing", "headers": "", "body": ""}))
	if missing["error"] != "" || missing["status"] != float64(404) {
		t.Fatalf("an error status was a failure: %v", missing)
	}

	server.Close()
	gone := decode(t, start(t, h, "sce-host-http-fetch", Params{"method": "GET", "url": server.URL + "/items", "headers": "", "body": ""}))
	if gone["error"] != "network" {
		t.Fatalf("a server that is not there was %v", gone)
	}
}

// kept answers every exchange 200 and keeps the method of each request it was
// given, in order.
type kept struct{ sent []string }

func (k *kept) Exchange(request HTTPRequest) (*HTTPResponse, error) {
	k.sent = append(k.sent, request.Method)
	return &HTTPResponse{Status: 200, Body: []byte("done")}, nil
}

// exchangeOf is an exchange's request of method to url, with a body.
func exchangeOf(method, url string) Params {
	return Params{"method": method, "url": url, "headers": "Content-Type: text/plain", "body": "one"}
}

// restartAs starts operation as invocation again, as a restore starts it.
func restartAs(t *testing.T, h *ReferenceHost, operation string, invocation Invocation, params Params) Outcome {
	t.Helper()
	outcome, served := h.Restart(operation, invocation, params)
	if !served {
		t.Fatalf("%s is a standard type and was not served", operation)
	}
	return outcome
}

// docs/adr/0150, D6: a POST or a PATCH started again by a restore may follow one
// the server applied, so it is not sent a second time and completes
// outcome_unknown with every other field at its zero; a refusal is judged first,
// as for any start.
func TestAPostOrAPatchStartedAgainByARestoreIsNotSentAgain(t *testing.T) {
	transport := &kept{}
	h := NewReferenceHost(NewScriptedClock(), transport)
	for n, method := range []string{"POST", "PATCH"} {
		started := Invocation{SessionID: "session", ID: "fetch", Start: uint64(n + 1)}
		sent := decode(t, startAs(t, h, "sce-host-http-fetch", started, exchangeOf(method, "https://api.example.com/items")))
		if sent["status"] != float64(200) || sent["error"] != "" {
			t.Fatalf("%s: the first start answered %v", method, sent)
		}
		again := decode(t, restartAs(t, h, "sce-host-http-fetch", started, exchangeOf(method, "https://api.example.com/items")))
		if again["error"] != "outcome_unknown" || again["status"] != float64(0) || again["headers"] != "" || again["body"] != "" {
			t.Fatalf("%s: the restart answered %v", method, again)
		}
	}
	refused := restartAs(t, h, "sce-host-http-fetch", Invocation{SessionID: "session", ID: "fetch", Start: 3},
		exchangeOf("POST", "ftp://api.example.com/items"))
	if refused.Kind != Refuse {
		t.Fatalf("an unaccepted request was answered %+v", refused)
	}
	if strings.Join(transport.sent, ",") != "POST,PATCH" {
		t.Fatalf("the transport was given %v, each once by its first start", transport.sent)
	}
	if starts := h.TakeStarts(); len(starts) != 5 {
		t.Fatalf("%d starts were recorded, not 5", len(starts))
	}
}

// docs/adr/0150, D6: a request of an idempotent method (RFC 9110 section 9.2.2)
// started again by a restore is sent again, as its first start sent it.
func TestARequestOfAnIdempotentMethodStartedAgainByARestoreIsSentAgain(t *testing.T) {
	for _, method := range []string{"GET", "HEAD", "PUT", "DELETE", "OPTIONS"} {
		transport := &kept{}
		h := NewReferenceHost(NewScriptedClock(), transport)
		again := decode(t, restartAs(t, h, "sce-host-http-fetch", Invocation{SessionID: "session", ID: "fetch", Start: 1},
			exchangeOf(method, "https://api.example.com/items")))
		if again["status"] != float64(200) || again["error"] != "" {
			t.Fatalf("%s: the restart answered %v", method, again)
		}
		if strings.Join(transport.sent, ",") != method {
			t.Fatalf("%s: the transport was given %v", method, transport.sent)
		}
	}
}

// answering answers every exchange 200 with the header lines and the body it
// holds, and counts the exchanges it was asked.
type answering struct {
	headers []HTTPHeader
	body    []byte
	asked   int
}

func (a *answering) Exchange(HTTPRequest) (*HTTPResponse, error) {
	a.asked++
	return &HTTPResponse{Status: 200, Headers: a.headers, Body: a.body}, nil
}

// get is a GET of url with the header lines headers and the body body.
func get(url, headers, body string) Params {
	return Params{"method": "GET", "url": url, "headers": headers, "body": body}
}

// docs/adr/0150, D1: a host judges an exchange by the named bounds of its
// records as the build of its machine resolved them, given as NamedBounds, in
// place of numbers of its own. A body of 20000 bytes, past the library's
// http_response_body of 16384, fails response_too_large at the library's
// numbers and is answered whole by a host given 65536, and by a NetTransport
// built to those bounds; so are header lines past http_response_headers; and a
// request past http_url, http_request_headers or http_request_body is refused
// at the library's numbers and sent at the moved ones.
func TestABuildMovesTheHTTPBoundsAndTheHostJudgesByThem(t *testing.T) {
	const url = "https://api.example.com/items"
	body := []byte(strings.Repeat("b", 20000))
	bodyMoved := LibraryBounds()
	bodyMoved.HTTPResponseBody = 65536

	library := NewReferenceHost(NewScriptedClock(), &answering{body: body})
	if answered := decode(t, start(t, library, "sce-host-http-fetch", get(url, "", ""))); answered["error"] != "response_too_large" {
		t.Fatalf("the library's numbers answered %v", answered["error"])
	}
	moved := NewReferenceHost(NewScriptedClock(), &answering{body: body})
	moved.SetNamedBounds(bodyMoved)
	if answered := decode(t, start(t, moved, "sce-host-http-fetch", get(url, "", ""))); answered["error"] != "" || answered["body"] != string(body) {
		t.Fatalf("the moved numbers answered %v", answered["error"])
	}

	// Header lines of 5008 bytes, past the library's 4096.
	line := []HTTPHeader{{Name: "X-Long", Value: strings.Repeat("v", 5000)}}
	library = NewReferenceHost(NewScriptedClock(), &answering{headers: line, body: body})
	library.SetNamedBounds(bodyMoved)
	if answered := decode(t, start(t, library, "sce-host-http-fetch", get(url, "", ""))); answered["error"] != "response_too_large" {
		t.Fatalf("header lines past the library's bound answered %v", answered["error"])
	}
	headersMoved := bodyMoved
	headersMoved.HTTPResponseHeaders = 8192
	moved = NewReferenceHost(NewScriptedClock(), &answering{headers: line, body: body})
	moved.SetNamedBounds(headersMoved)
	answered := decode(t, start(t, moved, "sce-host-http-fetch", get(url, "", "")))
	if answered["error"] != "" || len(answered["headers"].(string)) != len("x-long: ")+5000 {
		t.Fatalf("header lines within the moved bound answered %v", answered["error"])
	}

	// A request one byte past each of its three bounds.
	urlMoved, requestHeadersMoved, requestBodyMoved := LibraryBounds(), LibraryBounds(), LibraryBounds()
	urlMoved.HTTPURL = 4096
	requestHeadersMoved.HTTPRequestHeaders = 4096
	requestBodyMoved.HTTPRequestBody = 32768
	for _, request := range []struct {
		params Params
		bounds NamedBounds
	}{
		{get(url+"?q="+strings.Repeat("u", 2049-len(url)-3), "", ""), urlMoved},
		{get(url, "X-Long: "+strings.Repeat("h", 2049-len("X-Long: ")), ""), requestHeadersMoved},
		{get(url, "", strings.Repeat("r", 16385)), requestBodyMoved},
	} {
		refusing := &answering{body: []byte("done")}
		library := NewReferenceHost(NewScriptedClock(), refusing)
		if outcome := start(t, library, "sce-host-http-fetch", request.params); outcome.Kind != Refuse || refusing.asked != 0 {
			t.Fatalf("%+v: a request past the library's bound was %+v", request.bounds, outcome)
		}
		sending := &answering{body: []byte("done")}
		moved := NewReferenceHost(NewScriptedClock(), sending)
		moved.SetNamedBounds(request.bounds)
		if answered := decode(t, start(t, moved, "sce-host-http-fetch", request.params)); answered["error"] != "" || sending.asked != 1 {
			t.Fatalf("%+v: a request within the moved bound answered %v", request.bounds, answered["error"])
		}
	}

	// The network transport reads a body to the bound it is built to.
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write(body)
	}))
	defer server.Close()
	library = NewReferenceHost(NewScriptedClock(), NewNetTransport())
	if answered := decode(t, start(t, library, "sce-host-http-fetch", get(server.URL, "", ""))); answered["error"] != "response_too_large" {
		t.Fatalf("the library's transport answered %v", answered["error"])
	}
	moved = NewReferenceHost(NewScriptedClock(), NewNetTransportBoundedBy(bodyMoved))
	moved.SetNamedBounds(bodyMoved)
	if answered := decode(t, start(t, moved, "sce-host-http-fetch", get(server.URL, "", ""))); answered["error"] != "" || answered["body"] != string(body) {
		t.Fatalf("the transport built to the moved bounds answered %v", answered["error"])
	}
}
