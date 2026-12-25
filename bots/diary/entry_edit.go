package main

import (
	"context"
	"strconv"
	"strings"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) patchAndShow(ctx context.Context, s *botmw.Session, cur msgRef, id int64, p apiclient.EntryPatch, back, toast string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	e, err := b.api.DiaryPatch(ctx, id, p)
	if p.Volumes != nil && apiclient.IsCode(err, "invalid_payload") {
		return words(s.Lang, manga, "diary.err_no_episode")
	}
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.render(ctx, s, cur, b.entryView(ctx, s, e, back))
	return toast
}

func (b *Bot) setProgress(ctx context.Context, s *botmw.Session, cur msgRef, id int64, target int32, back string) string {
	return b.patchAndShow(ctx, s, cur, id, apiclient.EntryPatch{Progress: &target}, back, "")
}

// askReset просит подтвердить «с нуля»: прогресс обнуляется, дата окончания пропадает (оценка и заметка остаются).
func (b *Bot) askReset(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	b.render(ctx, s, cur, confirmView(s.Lang, "diary.confirm_reset", cardFromEntry(e), "diary.btn_yes_from_start", actResetYes, back))
	return ""
}

func (b *Bot) setRating(ctx context.Context, s *botmw.Session, cur msgRef, id int64, n int, back string) string {
	p := apiclient.EntryPatch{Rating: apiclient.Clear[int32]()}
	if n > 0 {
		p.Rating = apiclient.Value(int32(n))
	}
	return b.patchAndShow(ctx, s, cur, id, p, back, "")
}

func (b *Bot) pickStatus(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	b.render(ctx, s, cur, statusView(s.Lang, cardFromEntry(e), back))
}

// setStatus: возврат в «Запланировано» обнуляет прогресс и оценку, поэтому при их наличии просим подтверждение.
func (b *Bot) setStatus(ctx context.Context, s *botmw.Session, cur msgRef, id int64, st, back string, confirmed bool) string {
	name := statusCodes[st]
	if id == 0 || name == "" {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if st == "p" && !confirmed {
		e, err := b.api.DiaryEntry(ctx, id)
		if err != nil {
			return b.entryFailed(ctx, s, cur, err, back)
		}
		if e.Progress > 0 || e.Rating != nil {
			b.render(ctx, s, cur, confirmView(s.Lang, "diary.confirm_planned", cardFromEntry(e), "diary.btn_yes_reset", actStatusYes, back))
			return ""
		}
	}
	status := apiclient.Status(name)
	return b.patchAndShow(ctx, s, cur, id, apiclient.EntryPatch{Status: &status}, back, "")
}

func (b *Bot) pickRating(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	b.render(ctx, s, cur, ratingView(s.Lang, cardFromEntry(e), back))
}

// counter — что отмечают числом: серию (у манги главу) или том манги. Экран ввода, разбор и ответы у них общие.
type counter struct {
	fsm    string
	prompt func(lang string, c cardData, back, hint string) View
	patch  func(n int32) apiclient.EntryPatch
}

var (
	episodes = counter{fsmEpisode, episodePromptView, func(n int32) apiclient.EntryPatch { return apiclient.EntryPatch{Progress: &n} }}
	volumes  = counter{fsmVolume, volumePromptView, func(n int32) apiclient.EntryPatch { return apiclient.EntryPatch{Volumes: &n} }}
)

// askNumber просит ввести номер текстом: быстрее, чем нажимать «+1» много раз.
func (b *Bot) askNumber(ctx context.Context, s *botmw.Session, cur msgRef, what counter, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	ref := b.render(ctx, s, cur, what.prompt(s.Lang, cardFromEntry(e), back, ""))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: what.fsm, MsgID: ref.ID, TitleID: id, Back: back})
	return ""
}

// saveNumber: пришёл номер. Целевое значение уходит в API; допустимость (серия ещё не вышла, больше числа серий) решает он:
// отказ — подсказка, ожидание сохраняется.
func (b *Bot) saveNumber(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, what counter, text string) {
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
	// снова экран ввода с подсказкой; записи уже нет — её ошибка
	again := func(hint string) {
		e, err := b.api.DiaryEntry(ctx, fsm.TitleID)
		if err != nil {
			_ = b.store.ClearFSM(ctx, s.TelegramID)
			b.entryFailed(ctx, s, cur, err, fsm.Back)
			return
		}
		c := cardFromEntry(e)
		b.render(ctx, s, cur, what.prompt(s.Lang, c, fsm.Back, words(s.Lang, c.Media, hint)))
	}
	n, err := strconv.Atoi(strings.TrimSpace(text))
	if err != nil || n < 0 || n > 100000 {
		again("diary.episode_nan")
		return
	}
	e, err := b.api.DiaryPatch(ctx, fsm.TitleID, what.patch(int32(n)))
	if apiclient.IsCode(err, "invalid_payload") {
		again("diary.err_no_episode")
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, fsm.Back)
		return
	}
	b.render(ctx, s, cur, b.entryView(ctx, s, e, fsm.Back))
}

func (b *Bot) askNote(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	ref := b.render(ctx, s, cur, notePromptView(s.Lang, cardFromEntry(e), back))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmNote, MsgID: ref.ID, TitleID: id, Back: back})
}

// saveNote: пришёл текст заметки. Длину проверяет API; слишком длинную просим сократить, ожидание сохраняется.
func (b *Bot) saveNote(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, text string) {
	e, err := b.api.DiaryPatch(ctx, fsm.TitleID, apiclient.EntryPatch{Note: apiclient.Value(text)})
	if err != nil {
		if apiclient.IsCode(err, "invalid_payload") {
			b.screen().Forget(ctx, s.ChatID, m.ID)
			b.render(ctx, s, b.liveOr(ctx, s, fsm.MsgID), simpleView(i18n.T(s.Lang, "diary.note_too_long"),
				row(btn(i18n.T(s.Lang, "diary.btn_cancel"), actTitle, strconv.FormatInt(fsm.TitleID, 10), fsm.Back))))
			return
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.entryFailed(ctx, s, b.liveOr(ctx, s, fsm.MsgID), err, fsm.Back)
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	b.screen().Forget(ctx, s.ChatID, m.ID)
	b.render(ctx, s, b.liveOr(ctx, s, fsm.MsgID), b.entryView(ctx, s, e, fsm.Back))
}

func (b *Bot) askDelete(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) {
	e, err := b.api.DiaryEntry(ctx, id)
	if err != nil {
		b.entryFailed(ctx, s, cur, err, back)
		return
	}
	b.render(ctx, s, cur, confirmView(s.Lang, "diary.confirm_delete", cardFromEntry(e), "diary.btn_yes_delete", actDelYes, back))
}

func (b *Bot) deleteEntry(ctx context.Context, s *botmw.Session, cur msgRef, id int64, back string) string {
	if id == 0 {
		return i18n.T(s.Lang, "diary.stale_button")
	}
	if err := b.api.DiaryDelete(ctx, id); err != nil && !apiclient.IsCode(err, "not_found") {
		return b.entryFailed(ctx, s, cur, err, back)
	}
	// Запись убрана (или уже была убрана): возвращаемся туда, откуда пришли.
	next, ok := parseCallback(backCallback(back))
	if !ok {
		next = callback{Action: actMenu}
	}
	b.route(ctx, s, cur, next)
	return i18n.T(s.Lang, "diary.removed_toast")
}
