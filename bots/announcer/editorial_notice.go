package main

import (
	"context"
	"encoding/json"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/go-telegram/bot"
)

// Причины приходят кодами из сервиса публикаций (`crates/publisher/src/services/editorial/recovery.rs`).
var notices = map[string]string{
	"preparation":        "Выпуск не собрался. Подробности в журнале API. Тайтлы вернулись в отбор, выпуск можно собрать заново.",
	"delivery":           "Telegram несколько раз не принял сообщение. Проверьте права бота. Тайтлы вернулись в отбор, выпуск можно собрать заново.",
	"facts":              "Выпуск снят: его данные больше не подтверждаются. Можно собрать новый.",
	"unconfirmed":        "Telegram не подтвердил публикацию. Проверьте канал вручную: повторно выпуск не отправляем, чтобы не было дубля.",
	"expired":            "Выпуск не вышел: до конца дня его не одобрили или не успели отправить. Тайтлы вернулись в отбор.",
	"digest_preparation": "Утренний выпуск не собрался после нескольких попыток. Подробности в журнале API.",
	"digest_delivery":    "Telegram несколько раз не принял утренний выпуск. Проверьте права бота.",
	"digest_unconfirmed": "Telegram не подтвердил публикацию утреннего выпуска. Проверьте канал вручную: повторно не отправляем, чтобы не было дубля.",
	"digest_expired":     "Утренний выпуск не вышел: его не одобрили или не успели отправить в течение часа после времени выхода.",
	"digest_pin":         "Утренний выпуск опубликован, но закрепить его не получилось. Проверьте право бота закреплять сообщения.",
	"digest_unpin":       "Новый выпуск закреплён, но прежний закреп снять не получилось. Снимите его вручную.",
	"digest_edit":        "Расписание изменилось, но обновить утренний выпуск в канале не получилось.",
	"digest_auto":        "Дайджест выйдет сам в %s МСК. Чтобы остановить, нажмите «Отклонить».",
	"exhausted":          "Других подходящих тайтлов на сегодня нет. Выпуск остался прежним.",
	"voice":              "Модель не выбрана или не прислала пригодный текст, поэтому пост не собран. Проверьте модель в настройках рубрики.",
	"poll":               "Пост вышел, но опрос Telegram не принял. Итогов по нему не будет.",
	"topic":              "Сегодня день выпуска, а одобренной темы нет. Выберите тему выше или в админке: выпуск соберётся сам.",
	"auto":               "Выпуск выйдет сам в %s МСК. Чтобы остановить, нажмите «Отклонить». После правки новую версию нужно одобрить.",
	"shrunk":             "Из одобренного выпуска выпало: %s. Готовим новую версию без этого, её нужно одобрить заново.",
}

type editorialNotice struct {
	ID       int64  `json:"id"`
	Revision int32  `json:"revision"`
	Rubric   string `json:"rubric"`
	Topic    string `json:"topic"`
	Test     bool   `json:"test"`
	Reason   string `json:"reason"`
	Detail   string `json:"detail"`
}

// Сообщение о сбое выпуска в тему его рубрики. Неизвестная причина (API новее бота) не блокирует очередь событий.
func (d digestTransport) editorialNotice(ctx context.Context, tg *bot.Bot, data string) error {
	var n editorialNotice
	if err := json.Unmarshal([]byte(data), &n); err != nil || n.Rubric == "" || n.Topic == "" {
		d.log.Error("editorial notice", "data", data, "err", err)
		return nil
	}
	text, known := notices[n.Reason]
	if !known {
		d.log.Warn("editorial notice: unknown reason", "reason", n.Reason, "id", n.ID)
		return nil
	}
	text = strings.Replace(text, "%s", n.Detail, 1)
	state := apiclient.EditorialStateReviewing
	if n.Test {
		state = apiclient.EditorialStateTesting
	}
	thread, key, err := d.editorialTopic(ctx, tg, n.Rubric, n.Topic, state)
	if err != nil {
		return err
	}
	_, err = tg.SendMessage(ctx, &bot.SendMessageParams{ChatID: d.chat, MessageThreadID: thread, Text: text, DisableNotification: true})
	if err != nil {
		d.forgetTopic(ctx, key, err)
	}
	return err
}
