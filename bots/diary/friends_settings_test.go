package main

import (
	"strings"
	"testing"
	"time"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// viewButtonTexts — подписи всех кнопок экрана.
func viewButtonTexts(v View) []string {
	var out []string
	for _, r := range v.Rows {
		for _, b := range r {
			out = append(out, b.Text)
		}
	}
	return out
}

// styled возвращает подписи кнопок экрана с данным стилем.
func styled(v View, style string) []string {
	var out []string
	for _, r := range v.Rows {
		for _, b := range r {
			if b.Style == style {
				out = append(out, b.Text)
			}
		}
	}
	return out
}

func TestFriendScreenMarksThePersonalLevelOrInheritByColor(t *testing.T) {
	inherited := &apiclient.FriendItem{LinkId: 11, Name: "Боря", IShow: apiclient.LevelList, IShowCustom: false, TheyShow: apiclient.LevelNone}
	v := friendView("ru", inherited)
	if got := styled(v, styleSuccess); len(got) != 1 || !strings.Contains(got[0], "Как у всех") {
		t.Fatalf("без личной настройки подсвечено только «Как у всех»: %v", got)
	}
	if !strings.Contains(v.Rich, "(как у всех)") || !strings.Contains(v.Text, "(как у всех)") {
		t.Fatalf("экран должен сказать, что уровень общий: %q / %q", v.Text, v.Rich)
	}
	custom := &apiclient.FriendItem{LinkId: 11, Name: "Боря", IShow: apiclient.LevelRatings, IShowCustom: true, TheyShow: apiclient.LevelNone, AcceptShares: true}
	v = friendView("ru", custom)
	got := styled(v, styleSuccess)
	if len(got) != 2 || got[0] != "оценки" { // выбранный уровень и включённый приём рекомендаций; «Как у всех» не подсвечено
		t.Fatalf("с личной настройкой подсвечен только её уровень: %v", got)
	}
	if strings.Contains(v.Rich, "(как у всех)") {
		t.Fatalf("личный уровень не помечается как общий: %q", v.Rich)
	}
}

func TestInheritButtonSendsTheInheritValueAndAFriendOfTheSameLevelStaysClickable(t *testing.T) {
	b := friendsBot()
	b.press("up:11:i", 7, false)
	b.press("up:11:h", 7, false)
	fr := b.api.friends()
	if fr.called("Prefs:level=inherit") != 1 || fr.called("Prefs:level=history") != 1 {
		t.Fatalf("«как у всех» передаётся значением inherit: %v", fr.calls)
	}
	if _, ok := parseCallback("up:11:z"); !ok {
		t.Fatal("форма данных верная, неизвестный код отсеет обработчик")
	}
	b.press("up:11:z", 7, false)
	if fr.called("Prefs") != 2 {
		t.Fatalf("неизвестный код уровня не доходит до API: %v", fr.calls)
	}
}

func TestGlobalSettingsScreenShowsAndChangesTheDefaultLevelWithoutLosingTheRest(t *testing.T) {
	b := friendsBot()
	alias := "Анька"
	b.api.friends().settings = apiclient.FriendSettings{Alias: &alias, AcceptShares: true, DefaultLevel: apiclient.LevelNone}
	b.press("uf", 7, false)
	if !strings.Contains(b.tg.shownText(), "Показываю всем друзьям") {
		t.Fatalf("экран настроек: %q", b.tg.shownText())
	}
	b.press("ug:r", 7, false)
	fr := b.api.friends()
	if fr.called("SettingsPut:accept=1:level=ratings:alias=Анька") != 1 {
		t.Fatalf("общий уровень меняется, имя и приём остаются: %v", fr.calls)
	}
	b.press("uv:0", 7, false)
	if fr.called("SettingsPut:accept=0:alias=Анька") != 1 {
		t.Fatalf("приём меняется без смены уровня: %v", fr.calls)
	}
	if fr.settings.DefaultLevel != apiclient.LevelRatings {
		t.Fatalf("общий уровень не должен сбрасываться приёмом: %q", fr.settings.DefaultLevel)
	}
	v := friendsSettingsView("ru", &fr.settings)
	if got := styled(v, styleSuccess); len(got) != 1 || got[0] != "оценки" {
		t.Fatalf("выбранный общий уровень — цветом: %v", got)
	}
	checkScreen(t, "friends-settings", v, maxText)
	for _, d := range []string{"ug:h", "uv:1", "uf"} {
		if _, ok := parseCallback(d); !ok {
			t.Errorf("кнопка %q не проходит разбор", d)
		}
	}
	before := fr.called("SettingsPut")
	b.press("ug:x", 7, false)
	b.press("uv:2", 7, false)
	if fr.called("SettingsPut") != before {
		t.Fatalf("кривые данные не доходят до API: %v", fr.calls)
	}
	// на экране друзей есть вход в настройки
	if !strings.Contains(strings.Join(viewButtonTexts(friendsView("ru", &apiclient.FriendList{}, 0)), "|"), "Настройки показа") {
		t.Fatal("в списке друзей нет кнопки настроек показа")
	}
}

func TestUnnamedFriendsAreHealedFromTelegramOnceAndNeverBlockTheScreen(t *testing.T) {
	b := friendsBot()
	fr := b.api.friends()
	fr.unnamed = []int64{501, 502}
	b.tg.chats = map[int64]*models.ChatFullInfo{501: {FirstName: " Борис ", LastName: "Иванов"}}
	b.press("ul", 7, false)
	if fr.called("NamesPut") != 1 || len(fr.names) != 1 || fr.names[0].TelegramId != 501 || fr.names[0].Name != "Борис Иванов" {
		t.Fatalf("имя берётся из Telegram и пишется один раз: %v / %v", fr.names, fr.calls)
	}
	if fr.called("Friends") != 2 {
		t.Fatalf("после записи имён список перечитывается: %v", fr.calls)
	}
	// 502 Telegram не отдал (блок, скрытое имя): повторно в ближайшие часы не спрашиваем, экран работает
	calls := b.tg.chatCalls
	b.press("ul", 7, false)
	if b.tg.chatCalls != calls || !strings.Contains(b.tg.shownText(), "Друзья") {
		t.Fatalf("недавний отказ Telegram не повторяется (%d→%d): %q", calls, b.tg.chatCalls, b.tg.shownText())
	}
	// сбой API при запросе безымянных не ломает экран
	fr.err["Unnamed"] = notFound()
	b.press("uo:11", 7, false)
	if !strings.Contains(b.tg.shownText(), "Боря") {
		t.Fatalf("экран друга открывается и без самолечения: %q", b.tg.shownText())
	}
}

func TestNameTriesAllowARetryOnlyAfterTheWaitingPeriod(t *testing.T) {
	var n nameTries
	now := time.Now()
	if !n.take(1, now) || n.take(1, now.Add(nameRetry-1)) || !n.take(1, now.Add(nameRetry)) || !n.take(2, now) {
		t.Fatal("повторная попытка — не раньше срока, другой человек — сразу")
	}
	if got := telegramName("  Анна ", ""); got != "Анна" {
		t.Fatalf("имя без фамилии: %q", got)
	}
}
