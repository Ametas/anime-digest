package botmw

import (
	"regexp"
	"strings"
)

// Deep-link payload `/start <payload>`: Telegram разрешает до 64 символов из [A-Za-z0-9_-], поэтому части разделяются
// дефисом, а внутри части имя и значение — первым подчёркиванием:
//
//	ref_<код приглашения>   — реферальная ссылка (код: 10 hex-символов)
//	from_<бот>              — из какого бота пришёл человек (например from_diary)
//	plan_<тариф>            — какой тариф открыть (например plan_pro)
//	inv_<код>               — приглашение в друзья (код: 16 знаков a-z2-7); с другими частями не комбинируется по длине: 4+16 знаков
//	cf_<код>                — подтвердить опасное действие сайта в боте хаба (код: 24 знака a-z2-7)
//
// Части комбинируются: `from_diary-plan_pro`.
const maxPayloadLen = 64

var (
	refRe  = regexp.MustCompile(`^[0-9a-f]{10}$`)
	invRe  = regexp.MustCompile(`^[a-z2-7]{16}$`)
	cfRe   = regexp.MustCompile(`^[a-z2-7]{24}$`)
	nameRe = regexp.MustCompile(`^[a-z][a-z0-9_]{0,31}$`)
)

// StartParams — разобранный payload. Пустое поле = части нет (или она не прошла проверку формата).
type StartParams struct {
	Ref  string
	From string
	Plan string
	// Invite — код приглашения в друзей (не реферальный: это другая сущность).
	Invite string
	// Confirm — код подтверждения опасного действия сайта (бот хаба показывает запрос и кнопки).
	Confirm string
	Raw     string
}

// Empty сообщает, что в payload нет ни одной распознанной части.
func (p StartParams) Empty() bool {
	return p.Ref == "" && p.From == "" && p.Plan == "" && p.Invite == "" && p.Confirm == ""
}

// ParsePayload разбирает payload. Неизвестные и некорректные части молча отбрасываются: payload приходит от пользователя.
func ParsePayload(payload string) StartParams {
	p := StartParams{Raw: payload}
	if payload == "" || len(payload) > maxPayloadLen {
		return p
	}
	for _, part := range strings.Split(payload, "-") {
		name, value, ok := strings.Cut(part, "_")
		if !ok {
			continue
		}
		switch name {
		case "ref":
			if refRe.MatchString(value) {
				p.Ref = value
			}
		case "inv":
			if invRe.MatchString(value) {
				p.Invite = value
			}
		case "cf":
			if cfRe.MatchString(value) {
				p.Confirm = value
			}
		case "from":
			if nameRe.MatchString(value) {
				p.From = value
			}
		case "plan":
			if nameRe.MatchString(value) {
				p.Plan = value
			}
		}
	}
	return p
}

// ParseStartText разбирает текст сообщения: `/start`, `/start payload`, `/start@bot payload`.
// Второе значение — это вообще команда /start.
func ParseStartText(text string) (StartParams, bool) {
	fields := strings.Fields(text)
	if len(fields) == 0 {
		return StartParams{}, false
	}
	cmd, _, _ := strings.Cut(fields[0], "@")
	if cmd != "/start" {
		return StartParams{}, false
	}
	if len(fields) < 2 {
		return StartParams{}, true
	}
	return ParsePayload(fields[1]), true
}

// Encode собирает payload для ссылки. Части с неверным форматом пропускаются.
func (p StartParams) Encode() string {
	var parts []string
	if refRe.MatchString(p.Ref) {
		parts = append(parts, "ref_"+p.Ref)
	}
	if invRe.MatchString(p.Invite) {
		parts = append(parts, "inv_"+p.Invite)
	}
	if cfRe.MatchString(p.Confirm) {
		parts = append(parts, "cf_"+p.Confirm)
	}
	if nameRe.MatchString(p.From) {
		parts = append(parts, "from_"+p.From)
	}
	if nameRe.MatchString(p.Plan) {
		parts = append(parts, "plan_"+p.Plan)
	}
	out := strings.Join(parts, "-")
	if len(out) > maxPayloadLen {
		return ""
	}
	return out
}
