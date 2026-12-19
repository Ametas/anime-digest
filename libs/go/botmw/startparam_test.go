package botmw

import (
	"strings"
	"testing"
)

func TestParsePayload(t *testing.T) {
	cases := []struct {
		in   string
		want StartParams
	}{
		{"ref_0123456789", StartParams{Ref: "0123456789"}},
		{"from_diary", StartParams{From: "diary"}},
		{"plan_pro", StartParams{Plan: "pro"}},
		{"from_diary-plan_pro", StartParams{From: "diary", Plan: "pro"}},
		{"ref_abcdef0123-from_diary-plan_pro", StartParams{Ref: "abcdef0123", From: "diary", Plan: "pro"}},
		{"from_my_bot", StartParams{From: "my_bot"}},
		{"inv_abcdefghijklmnop", StartParams{Invite: "abcdefghijklmnop"}},
		{"inv_abcdefghijklmn2", StartParams{}},  // код другой длины
		{"inv_ABCDEFGHIJKLMNOP", StartParams{}}, // регистр и алфавит строгие
		{"inv_abcdefghijklmno1", StartParams{}}, // 1 вне алфавита base32
		{"inv_ab-from_diary", StartParams{From: "diary"}},
		{"cf_abcdefghijklmnopqrstuvwx", StartParams{Confirm: "abcdefghijklmnopqrstuvwx"}},
		{"cf_abcdefghijklmnopqrstuvw", StartParams{}},  // код подтверждения другой длины
		{"cf_abcdefghijklmnopqrstuv01", StartParams{}}, // 0 и 1 вне алфавита base32
		// мусор отбрасывается, а не ломает разбор
		{"ref_short", StartParams{}},
		{"ref_ABCDEF0123", StartParams{}},
		{"from_Bad-Name", StartParams{}},
		{"plan_", StartParams{}},
		{"unknown_x-from_diary", StartParams{From: "diary"}},
		{"", StartParams{}},
		{"----", StartParams{}},
	}
	for _, c := range cases {
		got := ParsePayload(c.in)
		got.Raw = ""
		if got != c.want {
			t.Errorf("ParsePayload(%q) = %+v, want %+v", c.in, got, c.want)
		}
	}
	long := "from_diary-plan_pro-ref_0123456789-" + strings.Repeat("x_y-", 10)
	if len(long) <= 64 {
		t.Fatalf("тестовая строка должна быть длиннее лимита Telegram: %d", len(long))
	}
	if got := ParsePayload(long); !got.Empty() {
		t.Errorf("слишком длинный payload должен игнорироваться: %+v", got)
	}
}

func TestParseStartText(t *testing.T) {
	cases := []struct {
		in      string
		start   bool
		payload string
	}{
		{"/start", true, ""},
		{"/start from_diary", true, "from_diary"},
		{"/start@AnimeHubBot plan_pro", true, "plan_pro"},
		{"  /start   ref_0123456789  extra", true, "ref_0123456789"},
		{"/startx", false, ""},
		{"привет", false, ""},
		{"", false, ""},
	}
	for _, c := range cases {
		p, isStart := ParseStartText(c.in)
		if isStart != c.start || p.Raw != c.payload && c.payload != "" {
			t.Errorf("ParseStartText(%q) = %+v,%v", c.in, p, isStart)
		}
	}
}

func TestEncodeRoundtripAndLimits(t *testing.T) {
	p := StartParams{Ref: "0123456789", From: "diary", Plan: "pro"}
	enc := p.Encode()
	if enc != "ref_0123456789-from_diary-plan_pro" || len(enc) > 64 {
		t.Fatalf("encode = %q", enc)
	}
	back := ParsePayload(enc)
	back.Raw = ""
	if back != p {
		t.Errorf("roundtrip: %+v", back)
	}
	if got := (StartParams{From: "Bad Name"}).Encode(); got != "" {
		t.Errorf("неверная часть должна пропускаться: %q", got)
	}
}
