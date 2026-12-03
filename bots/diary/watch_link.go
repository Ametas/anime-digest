package main

import (
	"context"
	"strconv"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/spa"
)

// Ссылка для просмотра: где пользователь смотрит тайтл. Хранит и проверяет API; здесь только экраны и ввод. Ссылка видна только владельцу.

// fillWatchLink спрашивает у API ссылку записи. Без ответа кнопок ссылки на карточке нет: состояние неизвестно, а «Добавить»
// поверх существующей ссылки её молча заменило бы.
func (b *Bot) fillWatchLink(ctx context.Context, c *cardData) {
	if !c.InDiary || c.ID <= 0 {
		return
	}
	if l, err := b.api.WatchLinkGet(ctx, c.ID); err == nil {
		c.Link, c.LinkKnown = l, true
	}
}

// linkRow — ряд «ссылка · Изм.» между рядом серий и заметкой. Одобренная и ожидающая проверки ссылка — кнопка-ссылка (название сайта);
// отклонённый сайт — кнопка-заглушка, которая открывает редактирование. Ссылки нет — ряда нет (есть кнопка «Добавить ссылку»).
func linkRow(lang string, c cardData, id, back string) []Button {
	if c.Link == nil {
		return nil
	}
	edit := btn(i18n.T(lang, "diary.btn_edit"), actLinkMenu, id, back)
	if c.Link.Status == apiclient.SiteRejected {
		return row(btn(i18n.T(lang, "diary.link_rejected"), actLinkMenu, id, back), edit)
	}
	return row(Button{Text: i18n.T(lang, "diary.link_label", "host", spa.Truncate(c.Link.Host, 32)), URL: c.Link.Url}, edit)
}

// linkMenuView — «Изм.» у ссылки: сама ссылка, статус проверки, изменить или удалить.
func linkMenuView(lang string, c cardData, back string) View {
	id := strconv.FormatInt(c.ID, 10)
	l := c.Link
	status := i18n.T(lang, "diary.link_status_"+l.Status)
	rows := [][]Button{
		row(btn(i18n.T(lang, "diary.btn_link_change"), actLinkAsk, id, back)),
		row(btn(i18n.T(lang, "diary.btn_link_delete"), actLinkDel, id, back)),
		row(btn(i18n.T(lang, "diary.btn_cancel"), actTitle, id, back)),
	}
	return View{Text: i18n.T(lang, "diary.link_menu", "name", spa.Truncate(c.Name, 100), "url", spa.Truncate(l.Url, 300), "status", status), Rows: rows}
}

func linkPromptView(lang string, c cardData, back, problem string) View {
	id := strconv.FormatInt(c.ID, 10)
	text := i18n.T(lang, "diary.link_prompt", "name", spa.Truncate(c.Name, 100))
	if problem != "" {
		text = problem + "\n\n" + text
	}
	return View{Text: text, Rows: [][]Button{row(btn(i18n.T(lang, "diary.btn_cancel"), actTitle, id, back))}}
}

// pickLink открывает «Изм.» у ссылки; ссылки уже нет — сразу просим новую.
func (b *Bot) pickLink(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	c := cardFromEntry(e)
	b.fillWatchLink(ctx, &c)
	if c.Link == nil {
		b.askLink(ctx, s, cur, id, back)
		return
	}
	b.render(ctx, s, cur, linkMenuView(s.Lang, c, back))
}

func (b *Bot) askLink(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	ref := b.render(ctx, s, cur, linkPromptView(s.Lang, cardFromEntry(e), back, ""))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmLink, MsgID: ref.ID, TitleID: id, Back: back})
}

// saveLink: пришёл текст ссылки. Разбор и допустимость решает API: «не годится» — подсказка, ожидание сохраняется; сохранено — карточка.
func (b *Bot) saveLink(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, text string) {
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
	if _, err := b.api.WatchLinkPut(ctx, fsm.TitleID, text); err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			if e, derr := b.api.DiaryEntry(ctx, fsm.TitleID); derr == nil {
				b.render(ctx, s, cur, linkPromptView(s.Lang, cardFromEntry(e), fsm.Back, i18n.T(s.Lang, "diary.link_bad")))
				return
			}
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.entryFailed(ctx, s, cur, err, fsm.Back)
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.showCard(ctx, s, cur, fsm.TitleID, fsm.Back, cardOpts{})
}

func (b *Bot) deleteLink(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return staleToast(s)
	}
	if err := b.api.WatchLinkDelete(ctx, id); err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	b.showCard(ctx, s, cur, id, back, cardOpts{})
	return i18n.T(s.Lang, "diary.link_removed_toast")
}
