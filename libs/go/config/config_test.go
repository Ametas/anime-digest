package config

import "testing"

func TestLoaderReportsAllMissing(t *testing.T) {
	t.Setenv("PRESENT", "x")
	var l Loader
	if got := l.Required("PRESENT"); got != "x" {
		t.Fatalf("got %q", got)
	}
	l.Required("MISSING_A")
	l.Required("MISSING_B")
	err := l.Err()
	if err == nil || err.Error() != "missing required env: [MISSING_A MISSING_B]" {
		t.Fatalf("unexpected error: %v", err)
	}
}

func TestGetDefault(t *testing.T) {
	if got := Get("UNSET_VAR_FOR_TEST", "def"); got != "def" {
		t.Fatalf("got %q", got)
	}
}

func TestChatID(t *testing.T) {
	for raw, want := range map[string]int64{"": 0, " -1001234567890 ": -1001234567890} {
		t.Setenv("CHAT", raw)
		if got, err := ChatID("CHAT"); err != nil || got != want {
			t.Errorf("ChatID(%q) = %d, %v", raw, got, err)
		}
	}
	for _, raw := range []string{"abc", "0", "-100x"} {
		t.Setenv("CHAT", raw)
		if _, err := ChatID("CHAT"); err == nil {
			t.Errorf("ChatID(%q) должен вернуть ошибку", raw)
		}
	}
}
