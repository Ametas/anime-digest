package main

import (
	"strings"
	"testing"
)

func TestCallbackDataRoundTripsAndStaysUnder64Bytes(t *testing.T) {
	back := backList("on_hold", "n", 99999)
	for _, data := range []string{
		cbData(actMenu), cbData(actList, "w", "r", "12"), cbData(actTitle, "9223372036854775807", back),
		cbData(actProgress, "9223372036854775807", "2147483647", back), cbData(actAdd, "123456789", "w", backSearch(88888)),
		cbData(actRateSet, "123456789", "10", back), cbData(actStatusSet, "123456789", "h", back),
	} {
		if len(data) > maxCallbackData {
			t.Errorf("%q: %d байт", data, len(data))
		}
		if _, ok := parseCallback(data); !ok {
			t.Errorf("%q не разбирается", data)
		}
	}
	cb, ok := parseCallback("p:77:15:l.w.r.2")
	if !ok || cb.Action != actProgress || cb.TitleID(0) != 77 || cb.Arg(2) != "l.w.r.2" {
		t.Fatalf("разбор: %+v %v", cb, ok)
	}
	if n, ok := cb.Int(1); !ok || n != 15 {
		t.Errorf("Int: %d %v", n, ok)
	}
}

func TestTooLongCallbackDataFallsBackToTheMenu(t *testing.T) {
	data := cbData(actTitle, "1", strings.Repeat("x", 80))
	if data != actMenu {
		t.Errorf("слишком длинные данные должны вести в меню, а не ломать кнопку: %q", data)
	}
}

func TestMalformedStaleAndForeignCallbacksAreRejected(t *testing.T) {
	for _, data := range []string{
		"", "zzz", "p", "p:1", "p:1:2", "p:1:2:3:4", "ls:w:r", "m:extra", "t:1", ":", "::",
		strings.Repeat("a", 65), "sp", "rs:1:2",
	} {
		if _, ok := parseCallback(data); ok {
			t.Errorf("%q не должно разбираться", data)
		}
	}
	// числа проверяются при использовании: мусор в id даёт 0
	cb, _ := parseCallback("t:abc:m")
	if cb.TitleID(0) != 0 {
		t.Error("id не число")
	}
	cb, _ = parseCallback("t:-5:m")
	if cb.TitleID(0) != 0 {
		t.Error("отрицательный id")
	}
}

func TestBackTokensLeadToTheRightScreenAndGarbageGoesToTheMenu(t *testing.T) {
	cases := map[string]string{
		backList("watching", "r", 3): "ls:w:r:3",
		backList("", "n", 1):         "ls:a:n:1",
		backList("dropped", "r", 2):  "ls:d:r:2",
		backSearch(4):                "sp:4",
		"m":                          "m",
		"":                           "m",
		"l.x.r.1":                    "m",
		"l.w.q.1":                    "m",
		"l.w.r.0":                    "m",
		"s.0":                        "m",
		"s.-3":                       "m",
		"junk":                       "m",
		"l.w.r":                      "m",
	}
	for token, want := range cases {
		if got := backCallback(token); got != want {
			t.Errorf("backCallback(%q) = %q, want %q", token, got, want)
		}
	}
}

func TestStatusCodesAreSymmetric(t *testing.T) {
	for code, name := range statusCodes {
		if code == "a" {
			continue
		}
		if statusCode(name) != code {
			t.Errorf("statusCode(%q) = %q, want %q", name, statusCode(name), code)
		}
	}
	if statusCode("") != "a" || statusCode("nonsense") != "a" {
		t.Error("пустой и неизвестный статус = «все»")
	}
}

func TestFSMEncodingSurvivesSeparatorsInTheBackToken(t *testing.T) {
	f := FSM{Kind: fsmNote, MsgID: 321, TitleID: 77, Back: "l.w.r.2"}
	if got := decodeFSM(f.encode()); got != f {
		t.Errorf("%+v != %+v", got, f)
	}
	if got := decodeFSM(""); got != (FSM{}) {
		t.Errorf("пустое состояние: %+v", got)
	}
	if got := decodeFSM("garbage"); got != (FSM{}) {
		t.Errorf("испорченное состояние: %+v", got)
	}
}
