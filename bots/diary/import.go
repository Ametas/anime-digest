package main

import (
	"context"
	"time"

	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

func (b *Bot) buyProRows(ctx context.Context, s *botmw.Session) [][]Button {
	return rowsFromMarkup(b.mw.BuyProKeyboard(ctx, s.Lang))
}

// showImport: идёт импорт — показываем его прогресс, иначе предлагаем выбрать источник.
func (b *Bot) showImport(ctx context.Context, s *botmw.Session, cur msgRef) {
	job, err := b.api.ImportActive(ctx)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	if job == nil {
		b.render(ctx, s, cur, importSourceView(s.Lang))
		return
	}
	ref := b.render(ctx, s, cur, importView(s.Lang, job, b.buyProRows(ctx, s)))
	b.watchImport(ctx, s, ref, job.Id.String())
}

func (b *Bot) refreshImport(ctx context.Context, s *botmw.Session, cur msgRef, id string) {
	job, err := b.api.ImportGet(ctx, id)
	if err != nil {
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	ref := b.render(ctx, s, cur, importView(s.Lang, job, b.buyProRows(ctx, s)))
	if !importFinished(job) {
		b.watchImport(ctx, s, ref, id)
	}
}

// askNick: выбран источник — просим ник и ждём его текстом. Пустой источник — прежняя кнопка Shikimori.
func (b *Bot) askNick(ctx context.Context, s *botmw.Session, cur msgRef, source string) {
	source = importSourceOrDefault(source)
	ref := b.render(ctx, s, cur, importAskView(s.Lang, source))
	_ = b.store.SetFSM(ctx, s.TelegramID, FSM{Kind: fsmNick, MsgID: ref.ID, Arg: source})
}

// startImport: пришёл ник. Задача создаётся сразу (импорт идёт в воркере), прогресс обновляется в том же сообщении.
func (b *Bot) startImport(ctx context.Context, s *botmw.Session, m *models.Message, fsm FSM, nick string) {
	b.screen().Forget(ctx, s.ChatID, m.ID)
	cur := b.liveOr(ctx, s, fsm.MsgID)
	source := importSourceOrDefault(fsm.Arg)
	job, err := b.api.ImportStart(ctx, source, nick)
	if err != nil {
		if ae, ok := apiclient.AsAPIError(err); ok {
			switch ae.Code {
			case "invalid_payload":
				b.render(ctx, s, cur, View{Text: i18n.T(s.Lang, "diary.import_bad_nick", "source", importSourceName(source)),
					Rows: [][]Button{row(btn(i18n.T(s.Lang, "diary.btn_cancel"), actImport))}})
				return // ожидание ника сохраняется
			case "feature_disabled":
				_ = b.store.ClearFSM(ctx, s.TelegramID)
				b.render(ctx, s, cur, b.limitView(ctx, s, ae, "m"))
				return
			case "conflict":
				_ = b.store.ClearFSM(ctx, s.TelegramID)
				b.showImport(ctx, s, cur)
				return
			}
		}
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.render(ctx, s, cur, b.failView(s, err, ""))
		return
	}
	_ = b.store.ClearFSM(ctx, s.TelegramID)
	ref := b.render(ctx, s, cur, importView(s.Lang, job, b.buyProRows(ctx, s)))
	b.watchImport(ctx, s, ref, job.Id.String())
}

const (
	defaultPollEvery = 4 * time.Second // не чаще, чем Telegram разрешает править одно сообщение
	maxWatch         = 6 * time.Hour
	maxEditFailures  = 3
)

// watchImport обновляет сообщение с прогрессом, пока импорт не закончится (живой прогресс «120/340»). На одного
// пользователя один наблюдатель: новый заменяет прежний. Рестарт бота наблюдателя обрывает, прогресс восстанавливается
// кнопкой «Обновить» или командой /import.
func (b *Bot) watchImport(ctx context.Context, s *botmw.Session, ref msgRef, jobID string) {
	if ref.ID == 0 {
		return
	}
	base := b.bg
	if base == nil {
		base = context.Background()
	}
	wctx, cancel := context.WithTimeout(apiclient.WithRequestID(apiclient.WithUser(base, s.TelegramID), s.RequestID), maxWatch)
	b.wmu.Lock()
	if b.watchers == nil {
		b.watchers = map[int64]context.CancelFunc{}
	}
	if prev := b.watchers[s.TelegramID]; prev != nil {
		prev()
	}
	b.watchers[s.TelegramID] = cancel
	b.wmu.Unlock()
	sess := *s
	go func() {
		defer cancel()
		every := b.pollEvery
		if every <= 0 {
			every = defaultPollEvery
		}
		failures := 0
		for {
			select {
			case <-wctx.Done():
				return
			case <-time.After(every):
			}
			job, err := b.api.ImportGet(wctx, jobID)
			if err != nil {
				if apiclient.IsCode(err, "not_found") {
					return
				}
				continue // временный сбой API: пробуем в следующий раз
			}
			before := ref
			ref = b.renderQuiet(wctx, &sess, ref, importView(sess.Lang, job, b.buyProRows(wctx, &sess)))
			if ref.ID == 0 || ref == (msgRef{}) {
				failures++
				ref = before
				if failures >= maxEditFailures {
					return // сообщение удалено или недоступно: перестаём
				}
			} else {
				failures = 0
			}
			if importFinished(job) {
				return
			}
		}
	}()
}

// renderQuiet правит сообщение прогресса, но никогда не шлёт новое взамен потерянного: наблюдатель не должен спамить.
func (b *Bot) renderQuiet(ctx context.Context, s *botmw.Session, cur msgRef, v View) msgRef {
	return b.screen().Update(ctx, s.ChatID, cur, v)
}

// routeImport выполняет кнопки группы «импорт»; ok=false — это кнопка другой группы.
func (b *Bot) routeImport(ctx context.Context, s *botmw.Session, cur msgRef, cb callback) (toast string, ok bool) {
	switch cb.Action {
	case actImport:
		_ = b.store.ClearFSM(ctx, s.TelegramID)
		b.showImport(ctx, s, cur)
	case actImportSrc:
		b.askNick(ctx, s, cur, "shikimori")
	case actImportKitsu:
		b.askNick(ctx, s, cur, "kitsu")
	case actImportHelp:
		b.render(ctx, s, cur, importHelpView(s.Lang))
	case actImportRef:
		b.refreshImport(ctx, s, cur, cb.Arg(0))
	default:
		return "", false
	}
	return "", true
}
