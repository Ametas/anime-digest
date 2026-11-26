package logger

import (
	"bytes"
	"encoding/json"
	"testing"
)

func TestJSONOutputHasService(t *testing.T) {
	var buf bytes.Buffer
	NewWriter(&buf, "announcer", "").Info("hello", "k", "v")
	var rec map[string]any
	if err := json.Unmarshal(buf.Bytes(), &rec); err != nil {
		t.Fatalf("not json: %v: %s", err, buf.String())
	}
	if rec["service"] != "announcer" || rec["msg"] != "hello" || rec["k"] != "v" {
		t.Fatalf("unexpected record: %v", rec)
	}
}
