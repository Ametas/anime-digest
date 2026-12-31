package main

import (
	"log/slog"
	"strings"
)

// callback_data кнопок: `<действие>[:<аргумент>...]`, не длиннее 64 байт (лимит Telegram).
// Кнопки идемпотентны: действия-изменения несут целевое значение («установить X»), а не «переключить»,
// поэтому повторное нажатие или повторная доставка апдейта дают то же состояние.
const maxCallbackData = 64

// Действия.
const (
	actMenu     = "m"       // главное меню
	actBots     = "bots"    // мои боты
	actPlan     = "plan"    // мой тариф
	actPro      = "pro"     // витрина Pro
	actBuy      = "buy"     // buy:<тариф> — выставить счёт
	actCancel   = "cancel"  // cancel — спросить, cancel:y — отключить автопродление
	actResume   = "resume"  // возобновить автопродление
	actFriends  = "friends" // друзья
	actSettings = "set"     // настройки
	actTZ       = "tz"      // tz — список, tz:<IANA> — выбрать, tz:other — ввести вручную
	actLang     = "lang"    // lang — список, lang:<код> — выбрать
	actDubs     = "dub"     // dub — список, dub:<auto|ru|none> — русская озвучка
	actDigest   = "dt"      // dt — список, dt:<HH:MM> — выбрать
	actQuiet    = "qh"      // qh — список, qh:<HHMM>-<HHMM> / qh:off
	actNotif    = "nt"      // nt:1 / nt:0
	actHelp     = "help"    // справка
	actSupport  = "sup"     // sup — написать в поддержку, sup:r — ответить на ответ, sup:<id сообщения> — отправить это сообщение
	actThread   = "supt"    // supt:<open|closed|spam>:<топик> — решение команды; работает только в группе поддержки
)

// cbData собирает callback_data. Слишком длинное значение — ошибка разработки: логируем и отдаём безопасное «меню».
func cbData(action string, args ...string) string {
	data := strings.Join(append([]string{action}, args...), ":")
	if len(data) > maxCallbackData {
		slog.Error("callback_data exceeds 64 bytes", "data", data)
		return actMenu
	}
	return data
}

// callback — разобранные данные кнопки.
type callback struct {
	Action string
	Args   []string
}

// Arg возвращает аргумент по номеру или пустую строку.
func (c callback) Arg(i int) string {
	if i < len(c.Args) {
		return c.Args[i]
	}
	return ""
}

// parseCallback разбирает данные кнопки. Аргументы могут содержать двоеточия (время `08:30`, зона `Europe/Moscow` — нет, но
// `HH:MM` — да), поэтому делим только по первому двоеточию: всё остальное — один аргумент.
func parseCallback(data string) (callback, bool) {
	if data == "" || len(data) > maxCallbackData {
		return callback{}, false
	}
	action, rest, hasArgs := strings.Cut(data, ":")
	cb := callback{Action: action}
	if hasArgs {
		cb.Args = []string{rest}
	}
	switch action {
	case actMenu, actBots, actPlan, actPro, actBuy, actCancel, actResume, actFriends, actSettings, actTZ, actLang, actDubs, actDigest, actQuiet, actNotif, actHelp, actSupport, actThread:
		return cb, true
	}
	return callback{}, false
}
