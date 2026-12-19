package main

import (
	"context"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/events"
	"github.com/ametas/anime-digest/libs/go/i18n"
	"github.com/ametas/anime-digest/libs/go/redisconsumer"
)

// Подтверждение опасных действий сайта (S2, docs/web-design.md §6.5а): выйти на всех устройствах, открыть админку. Сайт ждёт, пока
// человек нажмёт «Подтвердить» здесь: скрипт в браузере эту кнопку нажать не может. Запрос приходит двумя путями:
//   - событие `hub.confirm_request` (стрим `events.hub`), если бот может написать человеку первым;
//   - ссылка `t.me/<бот>?start=cf_<код>` с сайта, если не может (или сообщение потерялось).
// Решение принимает API (только от бота хаба и только от владельца запроса); бот показывает итог. Повторная доставка события даёт
// второе сообщение — это безопасно: решённый запрос не меняется.

const topicConfirmRequest = "hub.confirm_request"

// confirmRequest — данные события: что показать человеку. Без токенов и без сведений о других пользователях.
type confirmRequest struct {
	ID     string `json:"id"`
	Action string `json:"action"`
	IP     string `json:"ip"`
	Device string `json:"device"`
	ChatID int64  `json:"chat_id"`
	Lang   string `json:"lang"`
}

// actionLabel — действие человеческими словами; неизвестное (новое действие в API, бот ещё старый) — общий текст.
func actionLabel(lang, action string) string {
	switch action {
	case string(apiclient.LogoutAll), string(apiclient.AdminSession):
		return i18n.T(lang, "hub.confirm_action_"+action)
	}
	return i18n.T(lang, "hub.confirm_action_other")
}

// confirmAskView — запрос с кнопками. Кнопки несут только код: что подтверждается, API помнит сам.
func confirmAskView(lang, id, action, ip, device string) View {
	text := i18n.T(lang, "hub.confirm_ask", "action", actionLabel(lang, action), "ip", orDash(ip), "device", orDash(device))
	return View{Text: text, Rows: [][]Button{row(
		Button{Text: i18n.T(lang, "hub.confirm_yes"), Data: cbData(actConfirm, "y", id), Style: "success"},
		Button{Text: i18n.T(lang, "hub.confirm_no"), Data: cbData(actConfirm, "n", id), Style: "danger"},
	)}}
}

// confirmResultView — итог: подтверждено, отклонено или запрос уже недействителен.
func confirmResultView(lang string, c *apiclient.Confirmation) View {
	if c == nil {
		return simpleView(i18n.T(lang, "hub.confirm_gone"), toMenu(lang))
	}
	switch c.Decision {
	case apiclient.Approved:
		return simpleView(i18n.T(lang, "hub.confirm_approved", "action", actionLabel(lang, string(c.Action))), toMenu(lang))
	case apiclient.Denied:
		return simpleView(i18n.T(lang, "hub.confirm_denied"), toMenu(lang))
	}
	return confirmAskView(lang, c.Id, string(c.Action), c.Ip, c.Device)
}

// openConfirm — запрос по ссылке `?start=cf_<код>`: читаем его у API (чужой и истёкший — «недействителен»).
func (h *Hub) openConfirm(ctx context.Context, s *botmw.Session, msgID int, id string) {
	c, err := h.api.Confirmation(ctx, id)
	if err != nil {
		if apiclient.IsCode(err, "not_found") {
			h.show(ctx, s, msgID, confirmResultView(s.Lang, nil))
			return
		}
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return
	}
	h.show(ctx, s, msgID, confirmResultView(s.Lang, c))
}

// onConfirm — кнопка «Подтвердить»/«Отклонить»: `cf:y:<код>` или `cf:n:<код>`.
func (h *Hub) onConfirm(ctx context.Context, s *botmw.Session, msgID int, arg string) string {
	verdict, id := arg, ""
	if len(arg) > 2 && arg[1] == ':' {
		verdict, id = arg[:1], arg[2:]
	}
	if id == "" || (verdict != "y" && verdict != "n") {
		return ""
	}
	c, err := h.api.DecideConfirmation(ctx, id, verdict == "y")
	if err != nil {
		if apiclient.IsCode(err, "not_found") {
			h.show(ctx, s, msgID, confirmResultView(s.Lang, nil))
			return ""
		}
		h.fail(ctx, s, msgID, "hub.err_generic", err)
		return ""
	}
	h.show(ctx, s, msgID, confirmResultView(s.Lang, c))
	if c.Decision == apiclient.Approved {
		return i18n.T(s.Lang, "hub.confirm_toast_ok")
	}
	return ""
}

// handleDomainEvent — доменный стрим хаба (`events.hub`): из него бот берёт только запросы подтверждения, остальное пропускает.
// Испорченное событие отбрасывается; сбой Telegram — ошибка, событие повторится.
func (h *Hub) handleDomainEvent(ctx context.Context, ev redisconsumer.Event) error {
	env, err := events.FromFields(ev.Fields)
	if err != nil || env.Topic != topicConfirmRequest {
		return nil
	}
	var d confirmRequest
	if err := env.Decode(&d); err != nil || d.ID == "" || d.ChatID == 0 {
		h.log.Warn("malformed confirm request, dropped", "id", ev.ID)
		return nil
	}
	lang := d.Lang
	if lang == "" {
		lang = "ru"
	}
	// Не дошло (человек заблокировал бота) — не повторяем: на сайте есть ссылка на бота с тем же кодом.
	h.notify(ctx, d.ChatID, confirmAskView(lang, d.ID, d.Action, d.IP, d.Device))
	return nil
}
