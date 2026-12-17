// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Package round_trip holds the Go half of the codec round-trip contract
// tests (RFC variant-default-uniformity): default_round_trip_test.go and
// optional_field_test.go import codec packages that sce-codegen writes under
// ./generated/ from the tree go-round-trip
// (tools/codegen/trees/go-round-trip.toml).
//
// Workflow:
//
//	cargo build --bin sce-codegen --features cli -p sce-build
//	go generate ./backends/go/forge-runtime/round_trip/
//	go test    ./backends/go/forge-runtime/round_trip/
//
// The packages are ignored by version control (docs/adr/0097), so a lane
// runs `go generate` (or generate.sh directly) before `go test`: Go
// resolves an import at compile time, and a committed copy would go stale
// against the fixtures and the templates it is written from.
package round_trip

//go:generate ./generate.sh
