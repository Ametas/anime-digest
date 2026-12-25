package main

import (
	"context"
	"strings"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) onMessage(ctx context.Context, m *models.Message) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	text := strings.TrimSpace(m.Text)
	if strings.HasPrefix(text, "/") {
		cmd, args, _ := strings.Cut(text, " ")
		cmd, _, _ = strings.Cut(cmd, "@")
		b.screen().Forget(ctx, s.ChatID, m.ID) // команда не остаётся в чате: экран правится на месте
		b.onCommand(ctx, s, cmd, strings.TrimSpace(args))
		return
	}
	if m.Document != nil {
		b.onDocument(ctx, s, m)
		return
	}
	if text == "" {
		return
	}
	fsm, _ := b.store.FSM(ctx, s.TelegramID)
	switch fsm.Kind {
	case fsmNote:
		b.saveNote(ctx, s, m, fsm, text)
	case fsmLink:
		b.saveLink(ctx, s, m, fsm, text)
	case fsmNick:
		b.startImport(ctx, s, m, fsm, text)
	case fsmLead:
		b.saveLead(ctx, s, m, fsm, text)
	case fsmEpisode:
		b.saveNumber(ctx, s, m, fsm, episodes, text)
	case fsmVolume:
		b.saveNumber(ctx, s, m, fsm, volumes, text)
	default:
		// Ждём поиск или ничего не ждём: любой текст — это поиск по названию.
		b.screen().Forget(ctx, s.ChatID, m.ID)
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.runSearch(ctx, s, b.liveOr(ctx, s, fsm.MsgID), text)
	}
}

// commandScreen — адрес экрана, который открывает команда: от него «Назад» и «Меню» считают путь заново.
func commandScreen(cmd string) string {
	switch cmd {
	case "/list":
		return actListMem
	case "/dub":
		return actDubList
	case "/notify":
		return actNotifyAll
	case "/stats":
		return cbData(actStats, "a")
	case "/import":
		return actImport
	case "/search":
		return actSearchAsk
	}
	return actMenu
}

func (b *Bot) onCommand(ctx context.Context, s *botmw.Session, cmd, args string) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.navReset(ctx, s, commandScreen(cmd))
	cur := b.screen().Live(ctx, s.ChatID)
	switch cmd {
	case "/start", "/menu":
		if cmd == "/start" && s.Start.Invite != "" {
			b.showInvitePreview(ctx, s, cur, s.Start.Invite) // приглашение в друзья: предпросмотр, принимает человек сам
			return
		}
		b.showMenu(ctx, s, cur)
	case "/search":
		if args != "" {
			b.runSearch(ctx, s, cur, args)
			return
		}
		b.askSearch(ctx, s, cur)
	case "/list":
		b.showList(ctx, s, cur, "w", "r", 1)
	case "/dub":
		b.showDubList(ctx, s, cur)
	case "/notify":
		b.showNotifyAll(ctx, s, cur)
	case "/stats":
		b.showStats(ctx, s, cur, "a", "o")
	case "/import":
		b.showImport(ctx, s, cur)
	case "/help":
		b.render(ctx, s, cur, helpView(s.Lang))
	default:
		b.showMenu(ctx, s, cur)
	}
}

func (b *Bot) onCallback(ctx context.Context, q *models.CallbackQuery) {
	s := botmw.SessionFrom(ctx)
	if s == nil {
		return
	}
	cur := refOf(q.Message.Message)
	cb, ok := parseCallback(q.Data)
	if !ok {
		// Протухшая или испорченная кнопка: не падаем, говорим об этом и возвращаем в меню.
		b.answer(ctx, q.ID, i18n.T(s.Lang, "diary.stale_button"))
		b.showMenu(ctx, s, cur)
		return
	}
	var toast string
	if cb.Action == actBack {
		toast = b.goBack(ctx, s, cur)
	} else {
		b.trackNav(ctx, s, cb)
		toast = b.route(ctx, s, cur, cb)
	}
	b.answer(ctx, q.ID, toast)
}

// route выполняет действие кнопки; возвращает текст всплывающей подсказки (может быть пустым). Кнопки разобраны по фичам: каждая группа
// живёт рядом со своими экранами (`routeList`, `routeNotify`, …), здесь только порядок опроса и общие кнопки.
func (b *Bot) route(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) string {
	for _, r := range []func(context.Context, *botmw.Session, msgRef, callback) (string, bool){
		b.routeCore, b.routeFriends, b.routeList, b.routeNotify, b.routeFranchise, b.routeSearch, b.routeTitle, b.routeSettings, b.routeImport,
	} {
		if toast, ok := r(ctx, s, cur, cb); ok {
			return toast
		}
	}
	return ""
}

// routeCore — общие кнопки: меню, помощь и «пустая» кнопка.
func (b *Bot) routeCore(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actMenu:
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showMenu(ctx, s, cur)
	case actHelp:
		b.render(ctx, s, cur, helpView(s.Lang))
	case actNop:
		// крайняя стрелка страниц: ничего не делаем
	default:
		return "", false
	}
	return "", true
}

// staleToast — подсказка для кнопки, данные которой не прошли проверку (устарела или испорчена).
func staleToast(s *botmw.Session) string { return i18n.T(s.Lang, "diary.stale_button") }

func (b *Bot) showMenu(ctx context.Context, s *botmw.Session, cur msgRef) {
	sum, err := b.api.DiarySummary(ctx, anime)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.navReset(ctx, s, actMenu)
	var read *apiclient.Summary
	if b.mangaOn(ctx) {
		read, _ = b.api.DiarySummary(ctx, manga)
	}
	v := menuView(s.Lang, sum, read)
	if url := b.mw.AppLink(ctx, "diary"); url != "" {
		v.Rows = append(v.Rows, row(Button{Text: i18n.T(s.Lang, "diary.btn_app"), URL: url}))
	}
	b.renderBare(ctx, s, cur, v)
}
