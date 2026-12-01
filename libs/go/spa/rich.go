package spa

import (
	"context"
	"log/slog"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/emoji"
)

// Rich Messages (Bot API 10.1+) — сообщения с настоящей вёрсткой: таблицы с рамками, фото-блок, абзацы; к ним можно приложить inline-клавиатуру.
// Экран с [View.Rich] уходит через sendRichMessage и правится через editMessageText(rich_message). Если Telegram такое сообщение не принял,
// тот же экран показывается прежним способом (MarkdownV2 или обычный текст), так что бот не остаётся без экрана.

// RichSender — метод отправки Rich Message (есть у *bot.Bot). Если TG его не реализует, экран показывается по-старому.
type RichSender interface {
	SendRichMessage(ctx context.Context, p *bot.SendRichMessageParams) (*models.Message, error)
}

// RichGate помнит, как идут Rich Messages у бота, чтобы не слать заведомо неудачные запросы на каждый экран: после нескольких отказов подряд
// они на время отключаются (экраны идут запасным способом), а если не удаётся именно правка, экран заменяется новым сообщением.
// Нулевое значение готово к работе; общий на бота (хранить в самом боте, а не создавать на каждый апдейт). nil — без памяти.
type RichGate struct {
	mu           sync.Mutex
	failures     int
	offUntil     time.Time
	editFailures int
	editOffTill  time.Time
	now          func() time.Time
}

const (
	richFailuresToPause = 3
	richPause           = 10 * time.Minute
	// Правка отключается только после нескольких неудач подряд: одиночный отказ (сообщение удалено, устарело, сеть) не должен
	// на полчаса превращать каждый экран в «удалить и отправить заново». Любая удавшаяся правка счётчик сбрасывает.
	richEditFailuresToPause = 3
	richEditPause           = 5 * time.Minute
)

func (g *RichGate) clock() time.Time {
	if g.now != nil {
		return g.now()
	}
	return time.Now()
}

func (g *RichGate) allowed() bool {
	if g == nil {
		return true
	}
	g.mu.Lock()
	defer g.mu.Unlock()
	return !g.clock().Before(g.offUntil)
}

func (g *RichGate) editAllowed() bool {
	if g == nil {
		return true
	}
	g.mu.Lock()
	defer g.mu.Unlock()
	return !g.clock().Before(g.editOffTill)
}

func (g *RichGate) ok() {
	if g == nil {
		return
	}
	g.mu.Lock()
	g.failures = 0
	g.mu.Unlock()
}

func (g *RichGate) fail(log *slog.Logger) {
	if g == nil {
		return
	}
	g.mu.Lock()
	defer g.mu.Unlock()
	g.failures++
	if g.failures >= richFailuresToPause {
		g.failures = 0
		g.offUntil = g.clock().Add(richPause)
		log.Warn("rich messages are paused after repeated failures", "for", richPause.String())
	}
}

// editOK — правка удалась: счётчик неудач правки сбрасывается.
func (g *RichGate) editOK() {
	if g == nil {
		return
	}
	g.mu.Lock()
	g.editFailures = 0
	g.mu.Unlock()
}

func (g *RichGate) editFailed(log *slog.Logger) {
	if g == nil {
		return
	}
	g.mu.Lock()
	defer g.mu.Unlock()
	g.editFailures++
	if g.editFailures >= richEditFailuresToPause {
		g.editFailures = 0
		g.editOffTill = g.clock().Add(richEditPause)
		log.Warn("editing rich messages failed repeatedly: screens are replaced by new messages for a while", "for", richEditPause.String())
	}
}

// HTMLEscape экранирует текст для Rich HTML: `& < > "` — именованными сущностями, которые документированы для этого режима.
func HTMLEscape(s string) string {
	return strings.NewReplacer("&", "&amp;", "<", "&lt;", ">", "&gt;", `"`, "&quot;").Replace(s)
}

// RichCell — ячейка таблицы Rich HTML. Text — обычный текст (экранируется здесь, перевод строки — `<br>`); Bold выделяет его;
// Header делает ячейку заголовочной (`<th>`, без атрибутов: Colspan и Align для неё игнорируются); Align — "left", "center" (по умолчанию) или "right".
type RichCell struct {
	Text string
	// HTML — готовая разметка внутри ячейки (например, [RichInlineButton]); если задана, Text выводится перед ней обычным текстом.
	HTML    string
	Colspan int
	Bold    bool
	Header  bool
	Align   string
}

// HTMLText экранирует текст для Rich HTML и превращает переводы строк в `<br>`.
func HTMLText(s string) string {
	return strings.ReplaceAll(HTMLEscape(strings.TrimSpace(s)), "\n", "<br>")
}

// RichTable рисует таблицу Rich HTML с рамкой. Ячейки по умолчанию выровнены по центру, как в таблицах Telegram.
func RichTable(rows ...[]RichCell) string {
	var b strings.Builder
	b.WriteString("<table bordered>")
	for _, r := range rows {
		b.WriteString("<tr>")
		for _, c := range r {
			tag := "td"
			if c.Header {
				tag = "th"
			}
			b.WriteString("<" + tag)
			if !c.Header { // атрибуты документированы только для <td>; заголовочная ячейка идёт как в примере документации, без них
				if c.Colspan > 1 {
					b.WriteString(` colspan="` + strconv.Itoa(c.Colspan) + `"`)
				}
				align := c.Align
				if align == "" {
					align = "center"
				}
				b.WriteString(` align="` + align + `"`)
			}
			b.WriteString(">")
			text := HTMLText(c.Text)
			if c.Bold && text != "" {
				text = "<b>" + text + "</b>"
			}
			if c.HTML != "" && text != "" {
				text += " "
			}
			b.WriteString(text + c.HTML + "</" + tag + ">")
		}
		b.WriteString("</tr>")
	}
	b.WriteString("</table>")
	return b.String()
}

// RichInlineButton — одна кнопка внутри строки текста или ячейки таблицы (`<tg-button>`), без отдельного ряда.
func RichInlineButton(bt Button) string {
	return richButton(bt)
}

func richButton(bt Button) string {
	var b strings.Builder
	b.WriteString("<tg-button")
	if bt.URL != "" {
		b.WriteString(` type="url" url="` + HTMLEscape(bt.URL) + `"`)
	} else {
		b.WriteString(` type="callback_data" data="` + HTMLEscape(bt.Data) + `"`)
	}
	if bt.Style != "" {
		b.WriteString(` style="` + HTMLEscape(bt.Style) + `"`)
	}
	b.WriteString(">" + HTMLEscape(bt.Text) + "</tg-button>")
	return b.String()
}

// RichButtons вставляет ряд кнопок прямо в текст Rich Message (`<tg-button-row>`): нажатие приходит обычным callback_query.
// Кнопки с URL становятся ссылочными, остальные — callback. align — "left", "center" или "right".
func RichButtons(align string, buttons ...Button) string {
	if len(buttons) == 0 {
		return ""
	}
	var b strings.Builder
	b.WriteString(`<tg-button-row align="` + align + `">`)
	for _, bt := range buttons {
		b.WriteString(richButton(bt))
	}
	b.WriteString("</tg-button-row>")
	return b.String()
}

// RichDivider — горизонтальный разделитель между блоками Rich Message (например, перед кнопками в самом сообщении).
// Тег `<hr>` взят по аналогии с HTML-разметкой Telegraph и пока не проверен на живом Telegram; если он не принят, меняется только эта константа
// (в библиотеке моделей есть блок `divider`, то есть сам разделитель Rich Messages поддерживает).
const RichDivider = "<hr>"

// RichParagraph — абзац обычного текста.
func RichParagraph(text string) string { return "<p>" + HTMLEscape(text) + "</p>" }

// RichBoldParagraph — абзац жирным (заголовок экрана).
func RichBoldParagraph(text string) string { return "<p><b>" + HTMLEscape(text) + "</b></p>" }

// RichFromText превращает обычный текст экрана в Rich HTML: пустая строка разделяет абзацы, перевод строки внутри абзаца — `<br>`.
// Так любой текстовый экран можно показать Rich Message без отдельной вёрстки.
func RichFromText(text string) string {
	var b strings.Builder
	for _, para := range strings.Split(strings.TrimSpace(text), "\n\n") {
		para = strings.TrimSpace(para)
		if para == "" {
			continue
		}
		lines := strings.Split(para, "\n")
		for i := range lines {
			lines[i] = HTMLEscape(strings.TrimRight(lines[i], " \t"))
		}
		b.WriteString("<p>" + strings.Join(lines, "<br>") + "</p>")
	}
	return b.String()
}

// richBody — тело экрана в Rich HTML: готовая вёрстка экрана, а если её нет, его текст (для экранов с MarkdownV2 — текст без разметки).
func richBody(v View) string {
	switch {
	case v.Rich != "":
		return v.Rich
	case v.Markdown && v.Plain != "":
		return RichFromText(v.Plain)
	case v.Markdown:
		return RichFromText(StripMarkdown(v.Text))
	}
	return RichFromText(v.Text)
}

func richHTML(v View, withPoster bool) string {
	if withPoster {
		return `<img src="` + HTMLEscape(v.Poster) + `"/>` + richBody(v)
	}
	return richBody(v)
}

// renderRich показывает экран как Rich Message. Обычное текстовое сообщение правится в rich на месте (проверено владельцем бота), фото — нет:
// у фото правится только подпись, поэтому его заменяет новое сообщение. Второе значение — «обработано»; false отдаёт экран прежнему способу показа.
// Новое сообщение сначала отправляется, и только затем убирается старое: при отказе у человека остаётся прежний экран.
func (s *Screen) renderRich(ctx context.Context, chat int64, cur Ref, v View) (Ref, bool) {
	rs, ok := s.TG.(RichSender)
	if !ok || !s.Gate.allowed() {
		return Ref{}, false
	}
	withPoster := v.Poster != ""
	if withPoster {
		if bad, _ := s.Store.PosterBad(ctx, v.TitleID); bad {
			withPoster = false
		}
	}
	var markup models.ReplyMarkup
	if len(v.Rows) > 0 {
		markup = v.RichMarkup()
	}

	if cur.ID != 0 && !cur.Photo && s.Gate.editAllowed() {
		_, err := s.TG.EditMessageText(ctx, &bot.EditMessageTextParams{
			ChatID: chat, MessageID: cur.ID, RichMessage: &models.InputRichMessage{HTML: s.html(v, withPoster)}, ReplyMarkup: markup,
		})
		switch {
		case err == nil:
			s.Gate.ok()
			s.Gate.editOK()
			return Ref{ID: cur.ID, Rich: true}, true
		case isNotModified(err):
			return cur, true
		}
		s.log().Warn("edit rich message failed, sending a new one for this screen", "err", err)
		s.Gate.editFailed(s.log())
	}

	send := func(poster bool) (*models.Message, error) {
		return rs.SendRichMessage(ctx, &bot.SendRichMessageParams{
			ChatID: chat, RichMessage: models.InputRichMessage{HTML: s.html(v, poster)}, ReplyMarkup: markup,
		})
	}
	m, err := send(withPoster)
	if err != nil && withPoster {
		// Возможно, не загрузился постер: без него экран всё равно полезен.
		if m2, err2 := send(false); err2 == nil {
			s.log().Warn("rich message with a poster failed, sent without it", "title_id", v.TitleID, "err", err)
			_ = s.Store.MarkPosterBad(ctx, v.TitleID)
			m, err = m2, nil
		}
	}
	if err != nil {
		s.log().Warn("send rich message failed, falling back", "err", err)
		s.Gate.fail(s.log())
		return Ref{}, false
	}
	s.Gate.ok()
	if cur.ID != 0 {
		s.Forget(ctx, chat, cur.ID)
	}
	return Ref{ID: m.ID, Rich: true}, true
}

// Update правит уже показанное сообщение на месте и никогда не отправляет новое: для фоновых обновлений (прогресс импорта), которые не должны
// плодить сообщения, если исходное удалено. Возвращает ссылку на сообщение; нулевую — если правка не удалась.
func (s *Screen) Update(ctx context.Context, chat int64, cur Ref, v View) Ref {
	if cur.ID == 0 || cur.Photo {
		return Ref{}
	}
	if _, ok := s.TG.(RichSender); ok && !s.NoRich && (cur.Rich || s.Gate.allowed()) && s.Gate.editAllowed() {
		rv := s.emojiButtons(v)
		var markup models.ReplyMarkup
		if len(rv.Rows) > 0 {
			markup = rv.RichMarkup()
		}
		_, err := s.TG.EditMessageText(ctx, &bot.EditMessageTextParams{
			ChatID: chat, MessageID: cur.ID, RichMessage: &models.InputRichMessage{HTML: s.Emoji.Expand(richBody(rv), emoji.HTML)}, ReplyMarkup: markup,
		})
		switch {
		case err == nil:
			return Ref{ID: cur.ID, Rich: true}
		case isNotModified(err):
			return cur
		}
		s.log().Debug("update rich message failed", "err", err)
		return Ref{}
	}
	if cur.Rich {
		return Ref{} // rich-сообщение обычным текстом не правим
	}
	v = s.emojiClassic(v)
	p := &bot.EditMessageTextParams{ChatID: chat, MessageID: cur.ID, Text: FitText(plainText(v), MaxText)}
	if len(v.classicRows()) > 0 {
		p.ReplyMarkup = v.Markup()
	}
	if _, err := s.TG.EditMessageText(ctx, p); err != nil && !isNotModified(err) {
		s.log().Debug("update message failed", "err", err)
		return Ref{}
	}
	return cur
}

func plainText(v View) string {
	if !v.Markdown {
		return v.Text
	}
	if v.Plain != "" {
		return v.Plain
	}
	return StripMarkdown(v.Text)
}
