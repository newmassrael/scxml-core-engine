// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package hostfeatures

import (
	"bytes"
	"errors"
	"io"
	"log"
	"net/http"
	"slices"
	"sort"
	"strings"
	"unicode"
	"unicode/utf8"
)

// NamedBounds are the numbers of the named bounds of the records the host
// judges an exchange by, in bytes, and of what a network transport reads of a
// response (docs/adr/0150, D1). Each record bound is one the library's records
// name (`string[http_url=2048]`), and http_response_head one of the transport
// no record names; a build moves each with `sce-codegen --limit name=N`, the
// machine it writes declares each as a constant (`<Machine>LimitHttpUrl` and
// its neighbours), and the embedding gives the host those numbers.
type NamedBounds struct {
	// HTTPURL is http_url: the URL a fetch sends its request to.
	HTTPURL int
	// HTTPRequestHeaders is http_request_headers: the header lines of its request.
	HTTPRequestHeaders int
	// HTTPRequestBody is http_request_body: the body of its request.
	HTTPRequestBody int
	// HTTPResponseHeaders is http_response_headers: the header lines of the
	// answer it gives.
	HTTPResponseHeaders int
	// HTTPResponseBody is http_response_body: the body of the answer it gives,
	// the most of a body a network transport reads into a record.
	HTTPResponseBody int
	// HTTPResponseHead is http_response_head: the most of a response's head, its
	// status line and every field, a network transport reads. No record names it;
	// the build holds http_response_headers to at most it.
	HTTPResponseHead int
}

// LibraryBounds are the numbers the library's records write, which a build
// given no limit keeps and a host given none judges by.
func LibraryBounds() NamedBounds {
	return NamedBounds{
		HTTPURL:             2048,
		HTTPRequestHeaders:  2048,
		HTTPRequestBody:     16384,
		HTTPResponseHeaders: 4096,
		HTTPResponseBody:    16384,
		HTTPResponseHead:    65536,
	}
}

var methods = []string{"GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"}

// notIdempotent is the methods of methods RFC 9110 section 9.2.2 does not name
// idempotent: a server may apply each of them again when it is sent again.
var notIdempotent = []string{"POST", "PATCH"}

// HTTPHeader is one header field: its name and its value.
type HTTPHeader struct{ Name, Value string }

// HTTPRequest is what the host hands its transport: the request, its header lines
// already split into name and value.
type HTTPRequest struct {
	Method  string
	URL     string
	Headers []HTTPHeader
	Body    string
}

// HTTPResponse is what a transport answers: the response as it came.
type HTTPResponse struct {
	Status  int
	Headers []HTTPHeader
	Body    []byte
}

// Transport carries one exchange. A response is the answer; an error is a
// transport that got no response (name resolution, connection, TLS, or the
// connection ended); a nil response and a nil error is a transport that has not
// answered, and the host holds the exchange until it is cancelled.
type Transport interface {
	Exchange(request HTTPRequest) (*HTTPResponse, error)
}

// isToken is an RFC 9110 token: what a header name is made of.
func isToken(name string) bool {
	if name == "" {
		return false
	}
	for _, r := range name {
		ok := r < 128 && (unicode.IsLetter(r) || unicode.IsDigit(r) || strings.ContainsRune("!#$%&'*+-.^_`|~", r))
		if !ok {
			return false
		}
	}
	return true
}

// headerLines are the header lines of a request, split into name and value; false
// for a line that is not one. Empty lines are ignored, and the value is without
// the spaces and tabs around it.
func headerLines(text string) ([]HTTPHeader, bool) {
	headers := []HTTPHeader{}
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSuffix(line, "\r")
		if line == "" {
			continue
		}
		name, value, found := strings.Cut(line, ":")
		if !found || !isToken(name) {
			return nil, false
		}
		headers = append(headers, HTTPHeader{Name: name, Value: strings.Trim(value, " \t")})
	}
	return headers, true
}

// isHTTPURL is an absolute http or https URL with a host, and no ASCII space or
// control character (U+0000 to U+0020 and U+007F) in it.
func isHTTPURL(url string) bool {
	rest, ok := strings.CutPrefix(url, "http://")
	if !ok {
		rest, ok = strings.CutPrefix(url, "https://")
	}
	if !ok {
		return false
	}
	authority := rest
	if end := strings.IndexAny(rest, "/?#"); end >= 0 {
		authority = rest[:end]
	}
	if authority == "" || strings.HasPrefix(authority, ":") {
		return false
	}
	for _, r := range url {
		if r <= ' ' || r == 0x7f {
			return false
		}
	}
	return true
}

// acceptable is whether the arguments of an exchange are ones the operation
// accepts: each within the named bound of its field the host serves at
// (docs/adr/0150, D1), a method of the operation, an http or https URL and
// header lines.
func acceptable(method, url, headers, body string, bounds NamedBounds) bool {
	if len(url) > bounds.HTTPURL || len(headers) > bounds.HTTPRequestHeaders || len(body) > bounds.HTTPRequestBody {
		return false
	}
	listed := false
	for _, m := range methods {
		listed = listed || m == method
	}
	_, lines := headerLines(headers)
	return listed && isHTTPURL(url) && lines
}

// httpFetch is one exchange of sce-host-http-fetch, its arguments accepted.
//
// A restarted POST or PATCH may follow one the server already applied, and the
// host keeps no request to tell (docs/adr/0150, D6): it is not sent a second
// time and completes outcome_unknown, the one failure that does not say nothing
// changed. A request of another method is sent as a first start sends it.
func (h *ReferenceHost) httpFetch(id, method, url, headers, body string, restarted bool) Outcome {
	if restarted && slices.Contains(notIdempotent, method) {
		log.Printf("[sce] sce-host-http-fetch %s: a %s started again by a restore is not sent again", id, method)
		return failure("sce-host-http-fetch", "outcome_unknown")
	}
	lines, _ := headerLines(headers)
	response, err := h.transport.Exchange(HTTPRequest{Method: method, URL: url, Headers: lines, Body: body})
	if err != nil {
		return failure("sce-host-http-fetch", "network")
	}
	if response == nil {
		h.held = append(h.held, id)
		return Outcome{Kind: Hold}
	}
	fields := make([]string, 0, len(response.Headers))
	for _, header := range response.Headers {
		fields = append(fields, strings.ToLower(header.Name)+": "+strings.TrimSpace(header.Value))
	}
	joined := strings.Join(fields, "\n")
	// A response to HEAD has no body, whatever the transport carried.
	payload := response.Body
	if method == "HEAD" {
		payload = nil
	}
	// docs/adr/0150, D1: the answer's record holds its fields to the bounds the
	// build of the machine gave them.
	if len(joined) > h.bounds.HTTPResponseHeaders || len(payload) > h.bounds.HTTPResponseBody {
		return failure("sce-host-http-fetch", "response_too_large")
	}
	if !utf8.Valid(payload) {
		return failure("sce-host-http-fetch", "invalid_body")
	}
	return record(map[string]any{"status": response.Status, "headers": joined, "body": string(payload)})
}

// NetTransport carries an exchange over the standard library's HTTP client. It
// follows no redirect and keeps no cookie. The client keeps a response's fields in
// a map, so the order they were received in is lost: they are given sorted by
// name, which is the order a transport that cannot give the received one gives.
// It reads at most MaxResponseBytes of a body, one past it being enough to see
// it passed.
type NetTransport struct {
	Client           *http.Client
	MaxResponseBytes int
}

// NewNetTransport is a transport over a client that follows no redirect, at
// the library's bounds.
func NewNetTransport() *NetTransport { return NewNetTransportBoundedBy(LibraryBounds()) }

// NewNetTransportBoundedBy is a transport over a client that follows no
// redirect, which reads a response to the named bounds its host serves at
// (docs/adr/0150, D1): a body to http_response_body and a head to
// http_response_head, the numbers the build of the machine gave them.
func NewNetTransportBoundedBy(bounds NamedBounds) *NetTransport {
	carrier := http.DefaultTransport.(*http.Transport).Clone()
	carrier.MaxResponseHeaderBytes = int64(bounds.HTTPResponseHead)
	return &NetTransport{
		Client: &http.Client{
			Transport:     carrier,
			CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse },
		},
		MaxResponseBytes: bounds.HTTPResponseBody,
	}
}

// Exchange sends the request and reads the whole response. Any failure to get a
// response, a body that cannot be read to its end included, is an error.
func (t *NetTransport) Exchange(request HTTPRequest) (*HTTPResponse, error) {
	var body io.Reader
	if request.Body != "" {
		body = strings.NewReader(request.Body)
	}
	outgoing, err := http.NewRequest(request.Method, request.URL, body)
	if err != nil {
		return nil, err
	}
	for _, header := range request.Headers {
		outgoing.Header.Add(header.Name, header.Value)
	}
	response, err := t.Client.Do(outgoing)
	if err != nil {
		return nil, err
	}
	defer response.Body.Close()
	// Read one byte past the bound, which is enough to see it passed.
	payload, err := io.ReadAll(io.LimitReader(response.Body, int64(t.MaxResponseBytes)+1))
	if err != nil {
		return nil, errors.New("the body could not be read")
	}
	names := make([]string, 0, len(response.Header))
	for name := range response.Header {
		names = append(names, name)
	}
	sort.Strings(names)
	var headers []HTTPHeader
	for _, name := range names {
		for _, value := range response.Header[name] {
			headers = append(headers, HTTPHeader{Name: name, Value: value})
		}
	}
	return &HTTPResponse{Status: response.StatusCode, Headers: headers, Body: bytes.Clone(payload)}, nil
}
