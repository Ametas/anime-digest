package main

// ВРЕМЕННАЯ ЗАГЛУШКА интерфейса друзей (docs/friends-design.md). Экраны сделаны минимально и без оформления: визуальный дизайн — отдельная
// задача владельца, тексты и раскладку кнопок потом заменит дизайнер. Вся логика приватности, лимитов и блокировок — в API; бот ничего не решает
// и не кеширует данные друга (каждый показ — запрос к API). Ни сообщений между друзьями, ни поиска пользователей здесь нет и не будет:
// друзей добавляют только по приглашению (`/start inv_<код>`). Тексты — `friends_texts.go`, экраны — `friends_views.go`.

import (
	"context"
	"strconv"
	"sync/atomic"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/events"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
	"github.com/ametas/anime-digest/libs/go/spa"
)

const (
	topicFriendNotice = "diary.friend_notice"

	actFriends      = "ul" // список друзей
	actFriendOpen   = "uo" // uo:<связь> — экран друга
	actFriendDiary  = "ud" // ud:<связь> — дневник друга (первая страница, в пределах выданного им уровня)
	actFriendLevel  = "up" // up:<связь>:<n|l|r|h> — что я показываю этому другу (целевое значение)
	actFriendAccept = "ua" // ua:<связь>:<0|1> — принимать ли рекомендации от этого друга (целевое значение)
	actFriendDelAsk = "ur" // ur:<связь> — спросить, удалить ли друга
	actFriendDelYes = "uy" // uy:<связь> — подтверждено
	actFriendBlkAsk = "ub" // ub:<связь> — спросить, заблокировать ли
	actFriendBlkYes = "uq" // uq:<связь> — подтверждено
	actInviteNew    = "ui" // создать приглашение
	actShares       = "us" // ожидающие рекомендации
	actShareAccept  = "uw" // uw:<рекомендация> — добавить в дневник
	actShareDecline = "un" // un:<рекомендация> — отклонить
	actSharePick    = "uk" // uk:<тайтл>:<назад> — выбрать друга для отправки тайтла из карточки
	actShareSend    = "uz" // uz:<тайтл>:<связь>:<назад> — отправить
	actInviteYes    = "uc" // uc:<код> — принять приглашение после предпросмотра
)

// levelCodes — короткие коды уровней в кнопках.
var levelCodes = map[string]apiclient.Level{"n": apiclient.None, "l": apiclient.List, "r": apiclient.Ratings, "h": apiclient.History}

func levelCode(l apiclient.Level) string {
	for c, v := range levelCodes {
		if v == l {
			return c
		}
	}
	return "n"
}

// Username бота для deep-link-ссылок: берётся при регистрации в хабе (registerSelf).
var botUsername atomic.Pointer[string]

func inviteLink(code string) string {
	if u := botUsername.Load(); u != nil && *u != "" {
		return "https://t.me/" + *u + "?start=inv_" + code
	}
	return "/start inv_" + code // имя бота ещё не известно: код можно отправить командой
}

func (b *Bot) friendFail(ctx context.Context, s *botmw.Session, cur msgRef, err error) {
	if apiclient.IsCode(err, "not_found") {
		b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.friend_gone"), row(btn(i18n.T(s.Lang, "diary.btn_friends_back"), actFriends))))
		return
	}
	b.render(ctx, s, cur, b.failView(s, err, ""))
}

func (b *Bot) showFriends(ctx context.Context, s *botmw.Session, cur msgRef) {
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	l, err := b.api.Friends(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	shares, err := b.api.SharesIncoming(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, friendsView(s.Lang, l, len(shares)))
}

func (b *Bot) showFriend(ctx context.Context, s *botmw.Session, cur msgRef, link int64) {
	f, err := b.api.Friend(ctx, link)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	b.render(ctx, s, cur, friendView(s.Lang, f))
}

func (b *Bot) showFriendDiary(ctx context.Context, s *botmw.Session, cur msgRef, link int64) {
	f, err := b.api.Friend(ctx, link)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	d, err := b.api.FriendDiary(ctx, link, "", 10)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	b.render(ctx, s, cur, friendDiaryView(s.Lang, f.Name, strconv.FormatInt(link, 10), d))
}

func (b *Bot) showShares(ctx context.Context, s *botmw.Session, cur msgRef) {
	items, err := b.api.SharesIncoming(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, sharesView(s.Lang, items))
}

func (b *Bot) newInvite(ctx context.Context, s *botmw.Session, cur msgRef) {
	inv, err := b.api.FriendInviteCreate(ctx)
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok && (ae.Code == "limit_exceeded" || ae.Code == "rate_limited") {
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.invite_limit"), row(btn(i18n.T(s.Lang, "diary.btn_friends_back"), actFriends))))
			return
		}
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.invite_made", "link", inviteLink(inv.Code)),
		row(btn(i18n.T(s.Lang, "diary.btn_friends_back"), actFriends)), toMenu(s.Lang)))
}

// showInvitePreview — предпросмотр приглашения из deep-link: принимает человек сам, кнопкой, а не самим переходом по ссылке.
// Любая причина недействительности — один и тот же текст.
func (b *Bot) showInvitePreview(ctx context.Context, s *botmw.Session, cur msgRef, code string) {
	p, err := b.api.FriendInvitePreview(ctx, code)
	if err != nil {
		if apiclient.IsCode(err, "invite_invalid") {
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.invite_invalid"), toMenu(s.Lang)))
			return
		}
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.invite_preview", "name", spa.Truncate(p.InviterName, 40)),
		row(btn(i18n.T(s.Lang, "diary.btn_invite_accept"), actInviteYes, code), btn(i18n.T(s.Lang, "diary.btn_cancel"), actMenu))))
}

func (b *Bot) acceptInvite(ctx context.Context, s *botmw.Session, cur msgRef, code string) {
	r, err := b.api.FriendInviteAccept(ctx, code)
	if err != nil {
		if apiclient.IsCode(err, "invite_invalid") {
			b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.invite_invalid"), toMenu(s.Lang)))
			return
		}
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	link := strconv.FormatInt(r.LinkId, 10)
	b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.invite_done"),
		row(btn(i18n.T(s.Lang, "diary.btn_friends"), actFriendOpen, link)), toMenu(s.Lang)))
}

func (b *Bot) setFriendLevel(ctx context.Context, s *botmw.Session, cur msgRef, link int64, level apiclient.Level) {
	f, err := b.api.FriendPrefs(ctx, link, &level, nil)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	b.render(ctx, s, cur, friendView(s.Lang, f))
}

func (b *Bot) setFriendAccept(ctx context.Context, s *botmw.Session, cur msgRef, link int64, on bool) {
	f, err := b.api.FriendPrefs(ctx, link, nil, &on)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	b.render(ctx, s, cur, friendView(s.Lang, f))
}

func (b *Bot) confirmFriendAction(ctx context.Context, s *botmw.Session, cur msgRef, link int64, askKey, yes string) {
	f, err := b.api.Friend(ctx, link)
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	id := strconv.FormatInt(link, 10)
	b.render(ctx, s, cur, friendConfirmView(s.Lang, i18n.T(s.Lang, askKey, "name", spa.Truncate(f.Name, 40)), cbData(yes, id),
		btn(i18n.T(s.Lang, "diary.btn_cancel"), actFriendOpen, id)))
}

func (b *Bot) endFriendship(ctx context.Context, s *botmw.Session, cur msgRef, link int64, block bool) {
	var err error
	key := "diary.friend_removed"
	if block {
		err, key = b.api.FriendBlock(ctx, link), "diary.friend_blocked"
	} else {
		err = b.api.FriendRemove(ctx, link)
	}
	if err != nil {
		b.friendFail(ctx, s, cur, err)
		return
	}
	b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, key), row(btn(i18n.T(s.Lang, "diary.btn_friends_back"), actFriends)), toMenu(s.Lang)))
}

// pickFriend — выбор друга для отправки тайтла из карточки.
func (b *Bot) pickFriend(ctx context.Context, s *botmw.Session, cur msgRef, title, back string) {
	l, err := b.api.Friends(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, back))
		return
	}
	backBtn := Button{Text: i18n.T(s.Lang, "diary.btn_back"), Data: backCallback(back)}
	if len(l.Items) == 0 {
		b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.share_nofriends"), row(btn(i18n.T(s.Lang, "diary.btn_friends"), actFriends), backBtn)))
		return
	}
	var rows [][]Button
	for i, f := range l.Items {
		if i == 8 {
			break
		}
		rows = append(rows, row(btn(spa.Truncate(f.Name, 40), actShareSend, title, strconv.FormatInt(f.LinkId, 10), back)))
	}
	rows = append(rows, row(backBtn))
	b.render(ctx, s, cur, simpleView(i18n.T(s.Lang, "diary.share_pick"), rows...))
}

// sendShare отправляет тайтл другу; ответ — всплывающая подсказка, экран остаётся (возвращаем к карточке).
func (b *Bot) sendShare(ctx context.Context, s *botmw.Session, cur msgRef, title, link int64, back string) string {
	r, err := b.api.ShareSend(ctx, link, title)
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok {
			switch ae.Code {
			case "share_unavailable":
				return i18n.T(s.Lang, "diary.share_unavailable")
			case "limit_exceeded", "rate_limited":
				return i18n.T(s.Lang, "diary.share_limit")
			case "not_found":
				return i18n.T(s.Lang, "diary.friend_gone")
			}
		}
		b.render(ctx, s, cur, b.failView(s, err, back))
		return ""
	}
	if msg := b.showCard(ctx, s, cur, title, back, cardOpts{}); msg != "" {
		return msg
	}
	if !r.Created {
		return i18n.T(s.Lang, "diary.share_exists")
	}
	return i18n.T(s.Lang, "diary.share_sent")
}

func (b *Bot) answerShare(ctx context.Context, s *botmw.Session, cur msgRef, id int64, accept bool) string {
	var toast string
	if accept {
		r, err := b.api.ShareAccept(ctx, id)
		if err != nil {
			if apiclient.IsCode(err, "limit_exceeded") {
				b.render(ctx, s, cur, b.failView(s, err, ""))
				return ""
			}
			b.friendFail(ctx, s, cur, err)
			return ""
		}
		toast = i18n.T(s.Lang, "diary.share_added")
		if !r.Added {
			toast = i18n.T(s.Lang, "diary.share_have")
		}
	} else {
		if err := b.api.ShareDecline(ctx, id); err != nil {
			b.friendFail(ctx, s, cur, err)
			return ""
		}
		toast = i18n.T(s.Lang, "diary.share_declined")
	}
	b.showShares(ctx, s, cur)
	return toast
}

// friendActions — кнопки друзей (по ним `route` отдаёт управление `routeFriends`).
var friendActions = map[string]bool{
	actFriends: true, actFriendOpen: true, actFriendDiary: true, actFriendLevel: true, actFriendAccept: true, actFriendDelAsk: true,
	actFriendDelYes: true, actFriendBlkAsk: true, actFriendBlkYes: true, actInviteNew: true, actShares: true, actShareAccept: true,
	actShareDecline: true, actSharePick: true, actShareSend: true, actInviteYes: true,
}

// routeFriends выполняет кнопки друзей; ok=false — это не кнопка друзей.
func (b *Bot) routeFriends(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	if !friendActions[cb.Action] {
		return "", false
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	num := func(i int) (int64, bool) {
		n, err := strconv.ParseInt(cb.Arg(i), 10, 64)
		return n, err == nil && n > 0
	}
	stale := i18n.T(s.Lang, "diary.stale_button")
	switch cb.Action {
	case actFriends:
		b.showFriends(ctx, s, cur)
	case actInviteNew:
		b.newInvite(ctx, s, cur)
	case actShares:
		b.showShares(ctx, s, cur)
	case actInviteYes:
		b.acceptInvite(ctx, s, cur, cb.Arg(0))
	case actFriendOpen, actFriendDiary, actFriendDelAsk, actFriendDelYes, actFriendBlkAsk, actFriendBlkYes:
		link, valid := num(0)
		if !valid {
			return stale, true
		}
		switch cb.Action {
		case actFriendOpen:
			b.showFriend(ctx, s, cur, link)
		case actFriendDiary:
			b.showFriendDiary(ctx, s, cur, link)
		case actFriendDelAsk:
			b.confirmFriendAction(ctx, s, cur, link, "diary.friend_del_ask", actFriendDelYes)
		case actFriendBlkAsk:
			b.confirmFriendAction(ctx, s, cur, link, "diary.friend_block_ask", actFriendBlkYes)
		case actFriendDelYes:
			b.endFriendship(ctx, s, cur, link, false)
		case actFriendBlkYes:
			b.endFriendship(ctx, s, cur, link, true)
		}
	case actFriendLevel:
		link, valid := num(0)
		level, known := levelCodes[cb.Arg(1)]
		if !valid || !known {
			return stale, true
		}
		b.setFriendLevel(ctx, s, cur, link, level)
	case actFriendAccept:
		link, valid := num(0)
		if v := cb.Arg(1); !valid || (v != "0" && v != "1") {
			return stale, true
		}
		b.setFriendAccept(ctx, s, cur, link, cb.Arg(1) == "1")
	case actShareAccept, actShareDecline:
		id, valid := num(0)
		if !valid {
			return stale, true
		}
		return b.answerShare(ctx, s, cur, id, cb.Action == actShareAccept), true
	case actSharePick:
		if _, valid := num(0); !valid {
			return stale, true
		}
		b.pickFriend(ctx, s, cur, cb.Arg(0), cb.Arg(1))
	case actShareSend:
		title, v1 := num(0)
		link, v2 := num(1)
		if !v1 || !v2 {
			return stale, true
		}
		return b.sendShare(ctx, s, cur, title, link, cb.Arg(2)), true
	default:
		return "", false
	}
	return "", true
}

// friendNotice — данные события diary.friend_notice: только имя друга и название тайтла (без содержимого дневников и идентификаторов).
type friendNotice struct {
	Kind   string `json:"kind"` // invite_accepted | share_received
	Friend string `json:"friend"`
	Title  string `json:"title"`
	ChatID int64  `json:"chat_id"`
	Lang   string `json:"lang"`
}

// handleFriendNotice — событие diary.friend_notice. Доставка at-least-once: повтор по event_id второго сообщения не даёт.
func (b *Bot) handleFriendNotice(ctx context.Context, ev redisconsumer.Event, env events.Envelope) error {
	var n friendNotice
	if err := env.Decode(&n); err != nil || n.ChatID == 0 || (n.Kind != "invite_accepted" && n.Kind != "share_received") {
		b.log.Warn("malformed friend notice, dropped", "id", ev.ID)
		return nil
	}
	if b.dedup != nil {
		first, err := b.dedup.First(ctx, env.ID)
		if err != nil {
			return err
		}
		if !first {
			return nil
		}
	}
	return b.sendNotice(ctx, n.ChatID, friendNoticeView(n), ev.ID, env.ID)
}

// shareButton — кнопка «Другу» в карточке тайтла.
func shareButton(lang, id, back string) Button {
	return btn(i18n.T(lang, "diary.btn_share_to"), actSharePick, id, back)
}

// appendShare — «Другу» только у тайтла каталога (не у результата из источника, которого ещё нет у нас).
func appendShare(lang string, rows [][]Button, c cardData, id, back string) [][]Button {
	if c.ID <= 0 || c.SourceName != "" {
		return rows
	}
	return append(rows, row(shareButton(lang, id, back)))
}
