package main

import (
	"context"
	"errors"
	"strings"
	"testing"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

func TestStartShowsTheMenuAndResetsDialogState(t *testing.T) {
	h := newTestHub()
	_ = h.state.Set(h.ctx(), testUser, stateAwaitTZ, stateTTL)
	h.dispatch(h.ctx(), msgUpdate("/start", testUser))

	if len(h.tg.sent) != 1 || !strings.Contains(h.tg.sent[0].Text, "Хаб аниме-ботов") {
		t.Fatalf("sent: %+v", h.tg.sent)
	}
	if st, _ := h.state.Get(h.ctx(), testUser); st != "" {
		t.Errorf("состояние диалога не сброшено: %q", st)
	}
	if !hasButton(h.tg.lastMarkup(), "plan") || !hasButton(h.tg.lastMarkup(), "friends") {
		t.Error("в меню нет разделов")
	}
}

func TestDeepLinkWithAPlanOpensTheShowcaseAndFromShowsTheSource(t *testing.T) {
	h := newTestHub()
	h.api.plans = proPlans()
	s := h.session()
	s.IsStart = true
	s.Start = botmw.StartParams{From: "diary", Plan: "pro"}
	h.dispatch(h.ctxFor(s), msgUpdate("/start from_diary-plan_pro", testUser))

	if len(h.tg.sent) != 1 {
		t.Fatalf("приветствие и витрина — один экран, получили %d сообщений", len(h.tg.sent))
	}
	if !strings.Contains(h.tg.sent[0].Text, "«diary»") || !strings.Contains(h.tg.sent[0].Text, "Pro: 299 ⭐") {
		t.Errorf("экран: %q", h.tg.sent[0].Text)
	}
	if !hasButton(h.tg.lastMarkup(), "buy:pro") {
		t.Error("на витрине нет кнопки оформления")
	}
}

func TestButtonsEditTheSameMessageInsteadOfSendingNewOnes(t *testing.T) {
	h := newTestHub()
	h.api.ent = *proEnt(true)
	h.dispatch(h.ctx(), cbUpdate("plan", 55))

	if len(h.tg.sent) != 0 || len(h.tg.edits) != 1 {
		t.Fatalf("sent=%d edits=%d: ожидалась правка одного сообщения", len(h.tg.sent), len(h.tg.edits))
	}
	if h.tg.edits[0].MessageID != 55 || !strings.Contains(h.tg.edits[0].Text, "Ваш тариф: Pro") {
		t.Errorf("edit: %+v", h.tg.edits[0])
	}
	if len(h.tg.answers) != 1 || h.tg.answers[0].CallbackQueryID != "cb-1" {
		t.Errorf("на колбэк нужно отвечать всегда: %+v", h.tg.answers)
	}
	// «message is not modified» не ошибка: лишнего сообщения нет
	h.tg.editErr = errors.New("Bad Request: message is not modified")
	h.dispatch(h.ctx(), cbUpdate("plan", 55))
	if len(h.tg.sent) != 0 {
		t.Errorf("повторное нажатие не должно присылать новое сообщение: %d", len(h.tg.sent))
	}
	// настоящая ошибка редактирования (сообщение удалено): показываем экран новым сообщением
	h.tg.editErr = errors.New("Bad Request: message to edit not found")
	h.dispatch(h.ctx(), cbUpdate("plan", 55))
	if len(h.tg.sent) != 1 {
		t.Errorf("запасной путь: %d", len(h.tg.sent))
	}
}

func TestUnknownCallbacksAreAnsweredAndIgnored(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), cbUpdate("garbage:data", 1))
	if len(h.tg.edits)+len(h.tg.sent) != 0 || len(h.tg.answers) != 1 {
		t.Errorf("edits=%d sent=%d answers=%d", len(h.tg.edits), len(h.tg.sent), len(h.tg.answers))
	}
}

func TestMyBotsScreenComesFromTheRegistry(t *testing.T) {
	h := newTestHub()
	h.api.bots = []apiclient.BotInfo{{Code: "diary", Name: "Дневник", Url: p("https://t.me/diary_bot")}}
	h.dispatch(h.ctx(), cbUpdate("bots", 9))
	if !strings.Contains(h.tg.lastText(), "Дневник") || !hasURLButton(h.tg.lastMarkup(), "https://t.me/diary_bot") {
		t.Errorf("экран ботов: %q", h.tg.lastText())
	}
}

func TestFriendsScreenUsesTheBotsOwnLink(t *testing.T) {
	h := newTestHub()
	h.api.ref = apiclient.ReferralInfo{Code: "abcdef0123", StartParam: "ref_abcdef0123", InvitedTotal: 2}
	h.setUsername("anime_hub_bot")
	h.dispatch(h.ctx(), cbUpdate("friends", 3))
	if !strings.Contains(h.tg.lastText(), "https://t.me/anime_hub_bot?start=ref_abcdef0123") {
		t.Errorf("ссылка: %q", h.tg.lastText())
	}
}

// ---------- настройки ----------

func TestTimezoneButtonSetsTheZoneAndRerendersSettings(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), cbUpdate("tz:Europe/Berlin", 4))
	if len(h.api.patched) != 1 || h.api.patched[0].Timezone == nil || *h.api.patched[0].Timezone != "Europe/Berlin" {
		t.Fatalf("patched: %+v", h.api.patched)
	}
	if !strings.Contains(h.tg.lastText(), "Часовой пояс: Europe/Berlin") {
		t.Errorf("экран настроек: %q", h.tg.lastText())
	}
	if h.tg.answers[0].Text != "Сохранено" {
		t.Errorf("тост: %q", h.tg.answers[0].Text)
	}
	// повторное нажатие даёт то же состояние
	h.dispatch(h.ctx(), cbUpdate("tz:Europe/Berlin", 4))
	if h.api.profile.Timezone != "Europe/Berlin" {
		t.Error("повтор изменил состояние")
	}
}

func TestTypedTimezoneIsValidatedByTheAPIAndTheUserCanRetry(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), cbUpdate("tz:other", 4))
	if st, _ := h.state.Get(h.ctx(), testUser); st != stateAwaitTZ {
		t.Fatalf("после «Ввести вручную» бот должен ждать название: %q", st)
	}

	// неверное название: понятное сообщение, остаёмся в режиме ввода
	h.api.patchE = problem("invalid_payload")
	h.dispatch(h.ctx(), msgUpdate("Mars/Base", testUser))
	if !strings.Contains(h.tg.lastText(), "Не знаю такой часовой пояс") {
		t.Errorf("сообщение об ошибке: %q", h.tg.lastText())
	}
	if st, _ := h.state.Get(h.ctx(), testUser); st != stateAwaitTZ {
		t.Error("после ошибки бот должен продолжать ждать название")
	}

	// верное: сохраняется, режим ввода выключается
	h.api.patchE = nil
	h.dispatch(h.ctx(), msgUpdate("Asia/Tokyo", testUser))
	if !strings.Contains(h.tg.lastText(), "Часовой пояс сохранён: Asia/Tokyo") {
		t.Errorf("подтверждение: %q", h.tg.lastText())
	}
	if st, _ := h.state.Get(h.ctx(), testUser); st != "" {
		t.Errorf("режим ввода не выключен: %q", st)
	}
	// обычный текст вне режима ввода часового пояса не меняет настройки
	before := len(h.api.patched)
	h.dispatch(h.ctx(), msgUpdate("привет", testUser))
	if len(h.api.patched) != before || !strings.Contains(h.tg.lastText(), "Не понял") {
		t.Errorf("посторонний текст: patched=%d text=%q", len(h.api.patched), h.tg.lastText())
	}
}

func TestSettingsButtonsKeepOtherSettingsIntact(t *testing.T) {
	h := newTestHub()
	h.api.profile.Settings = apiclient.Settings{DigestTime: "09:00", NotificationsEnabled: true, QuietFrom: p("22:00"), QuietTo: p("08:00")}

	h.dispatch(h.ctx(), cbUpdate("nt:0", 1))
	got := h.api.puts[len(h.api.puts)-1]
	if got.NotificationsEnabled || got.DigestTime != "09:00" || got.QuietFrom == nil || *got.QuietFrom != "22:00" {
		t.Errorf("nt:0 не должен трогать остальное: %+v", got)
	}
	// повтор «выключить» оставляет то же состояние
	h.dispatch(h.ctx(), cbUpdate("nt:0", 1))
	if again := h.api.puts[len(h.api.puts)-1]; again.NotificationsEnabled || again.DigestTime != "09:00" {
		t.Errorf("повтор: %+v", again)
	}

	h.dispatch(h.ctx(), cbUpdate("dt:08:30", 1))
	if got := h.api.puts[len(h.api.puts)-1]; got.DigestTime != "08:30" || got.NotificationsEnabled {
		t.Errorf("dt: %+v", got)
	}
	h.dispatch(h.ctx(), cbUpdate("qh:2300-0700", 1))
	if got := h.api.puts[len(h.api.puts)-1]; got.QuietFrom == nil || *got.QuietFrom != "23:00" || *got.QuietTo != "07:00" {
		t.Errorf("qh: %+v", got)
	}
	h.dispatch(h.ctx(), cbUpdate("qh:off", 1))
	if got := h.api.puts[len(h.api.puts)-1]; got.QuietFrom != nil || got.QuietTo != nil {
		t.Errorf("qh:off: %+v", got)
	}
}

func TestSettingsFailuresShowAFriendlyMessage(t *testing.T) {
	h := newTestHub()
	h.api.putErr = errNet
	h.dispatch(h.ctx(), cbUpdate("nt:0", 1))
	if !strings.Contains(h.tg.lastText(), "Не удалось сохранить настройки") {
		t.Errorf("сообщение: %q", h.tg.lastText())
	}
	h.api.patchE = errNet
	h.dispatch(h.ctx(), cbUpdate("tz:Europe/Berlin", 1))
	if !strings.Contains(h.tg.lastText(), "Не удалось сохранить настройки") {
		t.Errorf("сообщение для часового пояса: %q", h.tg.lastText())
	}
}

// ---------- справка и требования Telegram ----------

func TestHelpPaySupportAndTermsAreAvailable(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), msgUpdate("/help", testUser))
	if !strings.Contains(h.tg.lastText(), "/paysupport") || !strings.Contains(h.tg.lastText(), "/terms") {
		t.Errorf("/help: %q", h.tg.lastText())
	}
	h.dispatch(h.ctx(), msgUpdate("/paysupport", testUser))
	if !strings.Contains(h.tg.lastText(), "администратору") {
		t.Errorf("/paysupport без контакта: %q", h.tg.lastText())
	}
	h.cfg.SupportContact = "@anime_support"
	h.dispatch(h.ctx(), msgUpdate("/paysupport", testUser))
	if !strings.Contains(h.tg.lastText(), "@anime_support") {
		t.Errorf("/paysupport: %q", h.tg.lastText())
	}
	h.dispatch(h.ctx(), msgUpdate("/terms", testUser))
	if !strings.Contains(h.tg.lastText(), "Telegram Stars") || !strings.Contains(h.tg.lastText(), "Временный текст") {
		t.Errorf("/terms по умолчанию: %q", h.tg.lastText())
	}
	h.cfg.TermsURL = "https://example.com/terms"
	h.dispatch(h.ctx(), msgUpdate("/terms@AnimeHubBot", testUser))
	if !strings.Contains(h.tg.lastText(), "https://example.com/terms") {
		t.Errorf("/terms со ссылкой: %q", h.tg.lastText())
	}
}

func TestUnknownCommandShowsTheMenu(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), msgUpdate("/nonsense", testUser))
	if !strings.Contains(h.tg.lastText(), "Хаб аниме-ботов") {
		t.Errorf("%q", h.tg.lastText())
	}
}

func TestUpdatesWithoutASessionAreIgnoredSafely(t *testing.T) {
	h := newTestHub()
	// контекст без сессии (например, апдейт без пользователя): ничего не отправляется и нет паники
	for _, u := range []string{"/start", "/menu"} {
		h.dispatch(botmwNoSession(), msgUpdate(u, testUser))
	}
	if len(h.tg.sent) != 0 {
		t.Errorf("sent: %d", len(h.tg.sent))
	}
	_ = time.Second
}

func TestCommandsEditTheLiveScreenAndRemoveTheUsersMessage(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), msgUpdate("/menu", testUser))
	if len(h.tg.sent) != 1 || len(h.tg.deleted) != 1 {
		t.Fatalf("первый экран: sent=%d deleted=%v", len(h.tg.sent), h.tg.deleted)
	}
	live, _ := h.live.Live(context.Background(), testUser)
	if live.ID == 0 {
		t.Fatal("живое сообщение запомнено")
	}
	h.dispatch(h.ctx(), msgUpdate("/help", testUser))
	if len(h.tg.sent) != 1 || len(h.tg.edits) != 1 || h.tg.edits[0].MessageID != live.ID {
		t.Errorf("вторая команда правит то же сообщение: sent=%d edits=%+v", len(h.tg.sent), h.tg.edits)
	}
}

func TestButtonOnAnOldMessageRemovesTheStaleLiveScreen(t *testing.T) {
	h := newTestHub()
	h.dispatch(h.ctx(), msgUpdate("/menu", testUser))
	live, _ := h.live.Live(context.Background(), testUser)
	h.tg.deleted = nil
	h.dispatch(h.ctx(), cbUpdate("help", 55))
	if len(h.tg.deleted) != 1 || h.tg.deleted[0] != live.ID {
		t.Errorf("старый живой экран удалён: %v", h.tg.deleted)
	}
}

// richTG — Telegram с поддержкой Rich Messages (как настоящий *bot.Bot).
type richTG struct {
	*fakeTG
	riches []*bot.SendRichMessageParams
}

func (r *richTG) SendRichMessage(_ context.Context, p *bot.SendRichMessageParams) (*models.Message, error) {
	r.mu.Lock()
	defer r.mu.Unlock()
	r.riches = append(r.riches, p)
	r.nextID++
	return &models.Message{ID: 200 + r.nextID, RichMessage: &models.RichMessage{}}, nil
}

func TestHubScreensAreRichMessagesAndButtonsEditThemInPlace(t *testing.T) {
	h := newTestHub()
	rt := &richTG{fakeTG: h.tg}
	h.Hub.tg = rt
	h.dispatch(h.ctx(), msgUpdate("/menu", testUser))
	if len(rt.riches) != 1 || len(h.tg.sent) != 0 {
		t.Fatalf("меню — rich: rich=%d sent=%d", len(rt.riches), len(h.tg.sent))
	}
	if html := rt.riches[0].RichMessage.HTML; !strings.HasPrefix(html, "<p>") {
		t.Errorf("текст разложен абзацами: %s", html)
	}
	live, _ := h.live.Live(context.Background(), testUser)
	if !live.Rich {
		t.Fatalf("живое сообщение — rich: %+v", live)
	}
	u := cbUpdate("help", live.ID)
	u.CallbackQuery.Message.Message.RichMessage = &models.RichMessage{}
	h.dispatch(h.ctx(), u)
	if len(rt.riches) != 1 || len(h.tg.edits) != 1 || h.tg.edits[0].RichMessage == nil || h.tg.edits[0].MessageID != live.ID {
		t.Errorf("кнопка правит rich-сообщение на месте: rich=%d edits=%+v", len(rt.riches), h.tg.edits)
	}
}

func TestHubRichMessagesCanBeSwitchedOff(t *testing.T) {
	h := newTestHub()
	rt := &richTG{fakeTG: h.tg}
	h.Hub.tg = rt
	h.Hub.noRich = true
	h.dispatch(h.ctx(), msgUpdate("/menu", testUser))
	if len(rt.riches) != 0 || len(h.tg.sent) != 1 {
		t.Errorf("HUB_RICH_MESSAGES=false: rich=%d sent=%d", len(rt.riches), len(h.tg.sent))
	}
}
