package main

import (
	"context"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"testing"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/emoji"
)

func TestEveryShortcodeInTheBotIsKnownToTheEmojiLibrary(t *testing.T) {
	files, _ := filepath.Glob("*.go")
	re := regexp.MustCompile(`"[^"\n]*"`)
	// шорткод — «:имя:», стоящий отдельно (после пробела, кавычки или скобки): ключи Redis вида "diary:fsm:%d" шорткодами не считаются
	code := regexp.MustCompile(`(?:^|[\s"(«])(:[a-z][a-z0-9_]{1,24}:)(?:[\s"),.!?»]|$)`)
	checked := 0
	for _, f := range files {
		if strings.HasSuffix(f, "_test.go") {
			continue
		}
		src, _ := os.ReadFile(f)
		for _, line := range re.FindAllString(string(src), -1) {
			for _, m := range code.FindAllStringSubmatch(line, -1) {
				sc := m[1]
				checked++
				if _, ok := emoji.Names[sc[1:len(sc)-1]]; !ok {
					t.Errorf("%s: неизвестный шорткод %s в %s", f, sc, line)
				}
			}
		}
	}
	if checked < 20 {
		t.Errorf("проверка не нашла шорткодов (%d): регулярное выражение сломано?", checked)
	}
}

func TestNoLiteralEmojiFromTheDictionaryRemainsInTheBotCode(t *testing.T) {
	files, _ := filepath.Glob("*.go")
	for _, f := range files {
		if strings.HasSuffix(f, "_test.go") {
			continue
		}
		src, _ := os.ReadFile(f)
		for name, char := range emoji.Names {
			// стрелки ◀ ▶ в подписях страниц остаются текстом (кнопка без текста недопустима), поэтому они не проверяются
			if name == "prev" || name == "next" {
				continue
			}
			if strings.Contains(string(src), char) || strings.Contains(string(src), strings.ReplaceAll(char, "️", "")) {
				t.Errorf("%s: эмодзи %q (%s) записан символом: пишите :%s:", f, char, name, name)
			}
		}
	}
}

func TestPremiumEmojiBecomeIconsOnTheBotsButtonsAndPlainSymbolsInText(t *testing.T) {
	b := newTestBot()
	lib := emoji.New("tgiosicons", func(context.Context, string) ([]emoji.Item, error) {
		return []emoji.Item{{Emoji: "🏠", ID: "111"}, {Emoji: "🔔", ID: "333"}, {Emoji: "📺", ID: "444"}}, nil
	}, nil)
	if err := lib.Load(context.Background()); err != nil {
		t.Fatal(err)
	}
	b.emoji = lib
	b.press("m", 50, false)
	var haveBell bool
	for _, r := range lastKeyboard(b) {
		for _, bt := range r {
			if strings.Contains(bt.Text, ":") {
				t.Errorf("шорткод дошёл до Telegram: %+v", bt)
			}
			if bt.CallbackData == actNotifyAll {
				haveBell = bt.IconCustomEmojiID == "333" && bt.Text == "Уведомления"
			}
		}
	}
	if !haveBell {
		t.Errorf("у кнопки уведомлений премиум-иконка и подпись без символа: %v", kbRows(b))
	}
	if txt := b.tg.shownText(); !strings.Contains(txt, "📺 Дневник просмотра") {
		t.Errorf("в обычном тексте — символ: %q", txt)
	}
	// кнопка «Меню» из ряда навигации: иконка есть там, где она есть в наборе
	b.press("se", 50, false)
	last := lastRow(b)
	if len(last) != 2 {
		t.Fatalf("%v", last)
	}
	var home models.InlineKeyboardButton
	for _, r := range lastKeyboard(b) {
		for _, bt := range r {
			if bt.CallbackData == actMenu {
				home = bt
			}
		}
	}
	if home.IconCustomEmojiID != "111" || home.Text != "Меню" {
		t.Errorf("кнопка «Меню»: %+v", home)
	}
}

func TestNotificationsGetPlainSymbolsAndIconsToo(t *testing.T) {
	b := dubBot()
	lib := emoji.New("x", func(context.Context, string) ([]emoji.Item, error) {
		return []emoji.Item{{Emoji: "🔔", ID: "333"}}, nil
	}, nil)
	_ = lib.Load(context.Background())
	b.emoji = lib
	deliver(t, b, "n1", topicNotifyRelease, notifyJSON(10, "before", 15, ""))
	if len(b.tg.sent) != 1 || strings.Contains(b.tg.sent[0].Text, ":") {
		t.Fatalf("в уведомлении нет шорткодов: %+v", b.tg.sent)
	}
}
