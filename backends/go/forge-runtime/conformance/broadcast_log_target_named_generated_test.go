// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

package conformance

// A broadcast log and its element whose names end in what Go reads as a build
// target: the log is broadcast_log_target_named_linux (a GOOS) and its element
// broadcast_log_target_named_arm (a GOARCH). The generator writes each to a file
// whose name Go builds everywhere (sce-build/src/go_file_name.rs), and generate.sh
// lays each file the set writes in the package its own package clause names, so
// the two packages compile on every target. Laid out by a file name spelled from
// the document's, the set fails in generate.sh; written under the document's
// own name, the element's package holds no file Go builds here and the import
// below stops the build.
//
// The two documents are target_named/*.scxml beside generate.sh: no other
// backend reads a file's name.

import (
	"testing"

	"github.com/newmassrael/sce-forge-runtime/broadcastlog"
	blognamedarm "github.com/newmassrael/sce-forge-runtime/conformance/generated/broadcast_log_target_named_arm"
	blognamedlinux "github.com/newmassrael/sce-forge-runtime/conformance/generated/broadcast_log_target_named_linux"
)

// The generated alias is the runtime's log, and the constructor builds one.
var _ *broadcastlog.Log = blognamedlinux.NewBroadcastLogTargetNamedLinux()

func TestBroadcastLogNamedForATargetIsBuiltAndReadBackOnEveryTarget(t *testing.T) {
	log := blognamedlinux.NewBroadcastLogTargetNamedLinux()
	publisher, ok := log.Publisher()
	if !ok {
		t.Fatal("a fresh log hands out its publisher")
	}
	sent := blognamedarm.MakeBroadcastLogTargetNamedArm(7, 0x0102)
	seq, err := blognamedlinux.Publish(publisher, &sent)
	if err != nil || seq != 0 {
		t.Fatalf("publishing %+v: sequence number %d, error %v; want 0 and none", sent, seq, err)
	}
	reader := log.ReaderOldest()
	answer, got, err := blognamedlinux.Read(log, &reader)
	if err != nil || answer.Kind != broadcastlog.ReadItem || answer.Seq != 0 {
		t.Fatalf("read: %+v, %v; want the item of sequence number 0", answer, err)
	}
	if got == nil || *got != sent {
		t.Fatalf("the entry came back as %+v, want %+v", got, sent)
	}
}
