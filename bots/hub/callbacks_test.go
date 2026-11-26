package main

import (
	"strings"
	"testing"
)

func TestCallbackRoundtripAndArgumentsWithColons(t *testing.T) {
	cases := []struct {
		data, action, arg string
	}{
		{"m", "m", ""},
		{"buy:pro", "buy", "pro"},
		{"tz:Europe/Moscow", "tz", "Europe/Moscow"},
		{"dt:08:30", "dt", "08:30"}, // время содержит двоеточие: аргумент не теряется
		{"qh:2200-0800", "qh", "2200-0800"},
		{"cancel:y", "cancel", "y"},
	}
	for _, c := range cases {
		cb, ok := parseCallback(c.data)
		if !ok || cb.Action != c.action || cb.Arg(0) != c.arg {
			t.Errorf("parseCallback(%q) = %+v,%v", c.data, cb, ok)
		}
	}
	if got := cbData(actDigest, "08:30"); got != "dt:08:30" {
		t.Errorf("cbData = %q", got)
	}
}

func TestUnknownOrOversizedCallbacksAreRejected(t *testing.T) {
	for _, bad := range []string{"", "unknown", "unknown:arg", ":x", strings.Repeat("a", 65), "buy" + strings.Repeat(":x", 40)} {
		if _, ok := parseCallback(bad); ok {
			t.Errorf("%q не должен приниматься", bad)
		}
	}
	// слишком длинные данные при сборке не уходят в Telegram: безопасный возврат в меню
	if got := cbData(actTZ, strings.Repeat("x", 80)); got != actMenu {
		t.Errorf("cbData для слишком длинных данных = %q", got)
	}
	if (callback{}).Arg(3) != "" {
		t.Error("Arg за границей должен возвращать пустую строку")
	}
}
