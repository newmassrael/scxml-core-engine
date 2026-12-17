// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Package integration anchors SCE Go integration-fixture state
// machines.
//
// Every `<stem>/*_sm.go` under `backends/go/tests/integration/<stem>/` is
// generated from a canonical fixture at
// `integration_resources/<stem>/<stem>.scxml`, as the tree manifest
// `tools/codegen/trees/go-integration.toml` declares, and every package under
// `static_datamodel/` as `tools/codegen/trees/go-static-datamodel.toml`
// declares. Neither tree is committed (docs/adr/0097): `go generate
// ./integration` writes both, through generate.sh beside this file, and the
// w3c-go gate runs it before `go test ./...`. The tests beside the machines
// are written by hand. The `integration/` parent dir is the Go counterpart to
// Rust's `backends/rust/tests/src/integration/` and Kotlin's
// `com.sce.integration` package — its sibling `backends/go/tests/generated/`
// is reserved for the W3C IRP harness so the W3C and integration trees stay
// disjoint at the directory level. See
// `docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md` for the per-backend layout
// convention.
//
// Workflow:
//
//	cargo build --bin sce-codegen --features cli -p sce-build
//	cd backends/go/tests
//	go generate ./integration
//	go test ./...
package integration

//go:generate ./generate.sh
