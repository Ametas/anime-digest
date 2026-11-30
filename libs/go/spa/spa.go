// Package spa — «одностраничный» интерфейс бота: у пользователя в чате всегда ровно один живой экран.
//
// Экран — одно сообщение, которое бот правит на месте (текст ↔ текст, фото ↔ фото). Когда тип сообщения меняется (текст ↔ фото) или
// правка невозможна, старое сообщение удаляется и отправляется новое, так что в чате остаётся один экран. Идентификатор живого
// сообщения хранится в [Store] (Redis), поэтому команды и текст пользователя правят то же сообщение, а не плодят новые; сообщения самого
// пользователя (команды, введённый запрос) бот убирает ([Screen.Forget]).
//
// Слой не знает про бизнес-логику: боты собирают [View] (чистая функция «данные → экран») и отдают его в [Screen.Show].
package spa

import (
	"context"
	"log/slog"
	"strings"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"

	"github.com/ametas/anime-digest/libs/go/emoji"
)

// Лимиты Telegram: подпись к фото — 1024, текст сообщения — 4096 (в UTF-16 кодовых единицах, после разбора разметки).
const (
	MaxCaption = 1024
	MaxText    = 4096
)

// Button — кнопка: либо Data (callback), либо URL. Style — цвет: "danger" (красная), "success" (зелёная), "primary" (синяя); пусто — обычная.
type Button struct {
	Text, Data, URL, Style string
	// Icon — идентификатор премиум-эмодзи иконки кнопки (`icon_custom_emoji_id`); пусто — без иконки. Заполняет [Screen] из шорткода
	// или эмодзи в начале подписи (см. [Screen.Emoji]).
	Icon string
}

// View — один экран: текст, ряды кнопок и необязательный постер.
type View struct {
	Text string
	Rows [][]Button
	// Inline — кнопки, которые в Rich Message вставлены прямо в текст (см. [RichButtons] в View.Rich), а без rich показываются обычной
	// клавиатурой над Rows. Так одни и те же действия есть в обоих видах экрана.
	Inline [][]Button
	// ClassicOnly — ряды, которые есть только в обычной клавиатуре (без rich): в Rich Message те же действия вставлены в таблицы своими
	// кнопками (например, карандаш в ячейке), поэтому внизу они не нужны. Идут после Inline и перед Rows.
	ClassicOnly [][]Button
	// Poster — URL постера; пусто — текстовый экран. Решение «фото или текст» принимает Screen (постер может не загрузиться).
	Poster string
	// TitleID — ключ кеша `file_id` постера.
	TitleID int64
	// Markdown — Text записан в MarkdownV2 и уже экранирован ([EscapeMarkdown], [CodeBlock]). Если Telegram отклонит разметку,
	// экран показывается обычным текстом: сначала Plain, а если он пуст — Text без разметки ([StripMarkdown]).
	Markdown bool
	Plain    string
	// Rich — готовая вёрстка экрана в Rich HTML (без постера: его Screen ставит первым блоком сам). Если не задана, Screen строит её из текста
	// экрана ([RichFromText]). Telegram с Rich Messages получает её; если он отказал, экран показывается по Text/Markdown/Plain как раньше.
	Rich string
}

func markupOf(rows [][]Button) *models.InlineKeyboardMarkup {
	m := &models.InlineKeyboardMarkup{}
	for _, row := range rows {
		var out []models.InlineKeyboardButton
		for _, b := range row {
			if b.URL != "" {
				out = append(out, models.InlineKeyboardButton{Text: b.Text, URL: b.URL, Style: b.Style, IconCustomEmojiID: b.Icon})
			} else {
				out = append(out, models.InlineKeyboardButton{Text: b.Text, CallbackData: b.Data, Style: b.Style, IconCustomEmojiID: b.Icon})
			}
		}
		m.InlineKeyboard = append(m.InlineKeyboard, out)
	}
	return m
}

// classicRows — клавиатура экрана без rich: встроенные кнопки, затем ряды только для обычного вида, затем остальные.
func (v View) classicRows() [][]Button {
	rows := append([][]Button{}, v.Inline...)
	rows = append(rows, v.ClassicOnly...)
	return append(rows, v.Rows...)
}

// Markup собирает клавиатуру для обычного сообщения: встроенные кнопки ([View.Inline]) и [View.Rows].
func (v View) Markup() *models.InlineKeyboardMarkup { return markupOf(v.classicRows()) }

// RichMarkup собирает клавиатуру для Rich Message: встроенные кнопки уже лежат в тексте, остаются только [View.Rows].
func (v View) RichMarkup() *models.InlineKeyboardMarkup { return markupOf(v.Rows) }

// Ref — сообщение, которое правим: id и его вид. Текст, фото и Rich Message друг в друга не правятся.
type Ref struct {
	ID    int
	Photo bool
	Rich  bool
}

// RefOf — ссылка на сообщение из апдейта (нулевая, если сообщения нет).
func RefOf(m *models.Message) Ref {
	if m == nil {
		return Ref{}
	}
	return Ref{ID: m.ID, Photo: len(m.Photo) > 0, Rich: m.RichMessage != nil}
}

// Telegram — методы Bot API, которые нужны экрану (их реализует *bot.Bot).
type Telegram interface {
	SendMessage(ctx context.Context, p *bot.SendMessageParams) (*models.Message, error)
	SendPhoto(ctx context.Context, p *bot.SendPhotoParams) (*models.Message, error)
	EditMessageText(ctx context.Context, p *bot.EditMessageTextParams) (*models.Message, error)
	EditMessageCaption(ctx context.Context, p *bot.EditMessageCaptionParams) (*models.Message, error)
	DeleteMessage(ctx context.Context, p *bot.DeleteMessageParams) (bool, error)
}

// Screen показывает экраны и помнит живое сообщение каждого чата.
type Screen struct {
	TG    Telegram
	Store Store
	Log   *slog.Logger
	// Gate — память об отказах Rich Messages, общая на бота (см. [RichGate]); NoRich выключает их совсем.
	Gate   *RichGate
	NoRich bool
	// Emoji — библиотека эмодзи ([emoji]): шорткоды `:имя:` в текстах и подписях кнопок превращаются в обычные символы или, когда набор
	// премиум-эмодзи загружен, в `<tg-emoji>` (Rich) и иконки кнопок. nil — обычные символы.
	Emoji *emoji.Library
}

func (s *Screen) log() *slog.Logger {
	if s.Log != nil {
		return s.Log
	}
	return slog.Default()
}

func isNotModified(err error) bool {
	return err != nil && strings.Contains(err.Error(), "message is not modified")
}

func isParseError(err error) bool {
	return err != nil && strings.Contains(err.Error(), "can't parse entities")
}

// Live — живое сообщение чата (нулевое, если его нет).
func (s *Screen) Live(ctx context.Context, chat int64) Ref {
	ref, err := s.Store.Live(ctx, chat)
	if err != nil {
		s.log().Warn("cannot read the live message", "err", err)
	}
	return ref
}

// Forget удаляет сообщение пользователя (команду, введённый текст): чат остаётся чистым. Ошибки (сообщение старше 48 часов и т. п.) не важны.
func (s *Screen) Forget(ctx context.Context, chat int64, id int) {
	if id == 0 {
		return
	}
	if _, err := s.TG.DeleteMessage(ctx, &bot.DeleteMessageParams{ChatID: chat, MessageID: id}); err != nil {
		s.log().Debug("delete message", "err", err)
	}
}

// Show показывает экран. cur — сообщение, которое нужно править: у кнопки это сообщение с кнопкой, у команды и текста — живое
// сообщение чата ([Screen.Live]); нулевое значение означает «живого сообщения нет, отправь новое». Возвращает итоговое сообщение
// и запоминает его как живое. Если кнопку нажали на сообщении, отличном от запомненного живого, устаревший экран удаляется:
// в чате остаётся один.
func (s *Screen) Show(ctx context.Context, chat int64, cur Ref, v View) Ref {
	if cur.ID != 0 {
		if live := s.Live(ctx, chat); live.ID != 0 && live.ID != cur.ID {
			s.Forget(ctx, chat, live.ID)
		}
	}
	ref := s.render(ctx, chat, cur, v)
	if ref.ID != 0 {
		if err := s.Store.SetLive(ctx, chat, ref); err != nil {
			s.log().Warn("cannot remember the live message", "err", err)
		}
	}
	return ref
}

// ShowLive — Show для команды или текста пользователя: правит живое сообщение чата.
func (s *Screen) ShowLive(ctx context.Context, chat int64, v View) Ref {
	return s.Show(ctx, chat, s.Live(ctx, chat), v)
}

// Push показывает экран новым сообщением: для уведомлений (оплата прошла, подписка не продлилась), которые должны дойти до человека
// пушем — правка старого сообщения его не вызывает. Прежний живой экран удаляется, новое сообщение становится живым.
func (s *Screen) Push(ctx context.Context, chat int64, v View) Ref {
	if live := s.Live(ctx, chat); live.ID != 0 {
		s.Forget(ctx, chat, live.ID)
	}
	return s.Show(ctx, chat, Ref{}, v)
}

func (s *Screen) photoSource(ctx context.Context, v View) (src string, cached bool) {
	if v.Poster == "" {
		return "", false
	}
	if bad, _ := s.Store.PosterBad(ctx, v.TitleID); bad {
		return "", false
	}
	if id, _ := s.Store.FileID(ctx, v.TitleID); id != "" {
		return id, true
	}
	return v.Poster, false
}

func (s *Screen) plain(v View) View {
	if !v.Markdown {
		return v
	}
	text := v.Plain
	if text == "" {
		text = StripMarkdown(v.Text)
	}
	v.Text, v.Markdown, v.Plain = text, false, ""
	return v
}

func parseMode(v View) models.ParseMode {
	if v.Markdown {
		return models.ParseModeMarkdown
	}
	return ""
}

func (s *Screen) sendText(ctx context.Context, chat int64, v View) Ref {
	p := &bot.SendMessageParams{ChatID: chat, Text: FitText(v.Text, MaxText), ParseMode: parseMode(v)}
	if len(v.classicRows()) > 0 {
		p.ReplyMarkup = v.Markup()
	}
	m, err := s.TG.SendMessage(ctx, p)
	if isParseError(err) {
		s.log().Warn("markdown rejected, falling back to plain text", "err", err)
		return s.sendText(ctx, chat, s.plain(v))
	}
	if err != nil {
		s.log().Error("send message", "err", err)
		return Ref{}
	}
	return RefOf(m)
}

func (s *Screen) render(ctx context.Context, chat int64, cur Ref, v View) Ref {
	if !s.NoRich {
		if ref, ok := s.renderRich(ctx, chat, cur, s.emojiButtons(v)); ok {
			return ref
		}
	}
	v = s.emojiClassic(v)
	src, cached := s.photoSource(ctx, v)
	if src == "" {
		return s.renderText(ctx, chat, cur, v)
	}
	return s.renderPhoto(ctx, chat, cur, v, src, cached)
}

// edited разбирает итог правки сообщения (одно место для текста и подписи): done — экран показан, ref — итоговая ссылка; иначе нужно слать новое.
// Разметку, которую Telegram отклонил, экран показывает обычным текстом.
func (s *Screen) edited(ctx context.Context, chat int64, cur Ref, v View, m *models.Message, err error, what string) (ref Ref, done bool) {
	switch {
	case err == nil:
		return RefOf(m), true
	case isNotModified(err):
		return cur, true
	case isParseError(err):
		s.log().Warn("markdown rejected, falling back to plain text", "err", err)
		return s.render(ctx, chat, cur, s.plain(v)), true
	}
	s.log().Warn(what+" failed, sending a new one", "err", err)
	return Ref{}, false
}

// renderText показывает текстовый экран: правит текстовое сообщение на месте, иначе отправляет новое и убирает старое.
func (s *Screen) renderText(ctx context.Context, chat int64, cur Ref, v View) Ref {
	if cur.ID != 0 && !cur.Photo && !cur.Rich {
		p := &bot.EditMessageTextParams{ChatID: chat, MessageID: cur.ID, Text: FitText(v.Text, MaxText), ParseMode: parseMode(v)}
		if len(v.Rows) > 0 {
			p.ReplyMarkup = v.Markup()
		}
		m, err := s.TG.EditMessageText(ctx, p)
		if ref, done := s.edited(ctx, chat, cur, v, m, err, "edit message"); done {
			return ref
		}
	}
	s.Forget(ctx, chat, cur.ID)
	return s.sendText(ctx, chat, v)
}

// renderPhoto показывает экран с постером: правит подпись фото на месте, иначе отправляет фото заново (src — file_id или ссылка).
func (s *Screen) renderPhoto(ctx context.Context, chat int64, cur Ref, v View, src string, cached bool) Ref {
	caption := FitText(v.Text, MaxCaption)
	if cur.ID != 0 && cur.Photo {
		m, err := s.TG.EditMessageCaption(ctx, &bot.EditMessageCaptionParams{
			ChatID: chat, MessageID: cur.ID, Caption: caption, ParseMode: parseMode(v), ReplyMarkup: v.Markup(),
		})
		if ref, done := s.edited(ctx, chat, cur, v, m, err, "edit caption"); done {
			return ref
		}
	}
	s.Forget(ctx, chat, cur.ID)
	m, err := s.TG.SendPhoto(ctx, &bot.SendPhotoParams{
		ChatID: chat, Photo: &models.InputFileString{Data: src}, Caption: caption, ParseMode: parseMode(v), ReplyMarkup: v.Markup(),
	})
	if isParseError(err) {
		s.log().Warn("markdown rejected, falling back to plain text", "err", err)
		return s.render(ctx, chat, Ref{}, s.plain(v))
	}
	if err != nil {
		// Telegram не смог получить картинку по ссылке (или file_id устарел): показываем текстовый экран.
		s.log().Warn("send photo failed, falling back to text", "title_id", v.TitleID, "err", err)
		_ = s.Store.MarkPosterBad(ctx, v.TitleID)
		return s.sendText(ctx, chat, v)
	}
	if !cached && len(m.Photo) > 0 {
		_ = s.Store.SetFileID(ctx, v.TitleID, m.Photo[len(m.Photo)-1].FileID)
	}
	return RefOf(m)
}

// emojiKeys — подписи кнопок клавиатуры: эмодзи в начале (шорткод или символ) уходит в иконку кнопки, если премиум-набор его знает;
// иначе остаётся обычным символом. Встроенные в текст кнопки (Inline) иконок не имеют: у них только обычные символы.
func (s *Screen) emojiButtons(v View) View {
	conv := func(rows [][]Button, icons bool) [][]Button {
		if len(rows) == 0 {
			return rows
		}
		out := make([][]Button, len(rows))
		for i, r := range rows {
			out[i] = make([]Button, len(r))
			for j, b := range r {
				if icons {
					b.Icon, b.Text = s.Emoji.Leading(b.Text)
				} else {
					b.Text = s.Emoji.Expand(b.Text, emoji.Plain)
				}
				out[i][j] = b
			}
		}
		return out
	}
	v.Rows = conv(v.Rows, true)
	v.ClassicOnly = conv(v.ClassicOnly, true)
	v.Inline = conv(v.Inline, false)
	return v
}

// emojiClassic — экран для обычного сообщения: шорткоды в тексте становятся обычными символами (подписи кнопок уже обработаны).
func (s *Screen) emojiClassic(v View) View {
	v = s.emojiButtons(v)
	v.Text = s.Emoji.Expand(v.Text, emoji.Plain)
	v.Plain = s.Emoji.Expand(v.Plain, emoji.Plain)
	return v
}

// Prepare — экран для отправки в обычное сообщение мимо Screen (уведомления): шорткоды и иконки кнопок обработаны.
func (s *Screen) Prepare(v View) View { return s.emojiClassic(v) }

// html — Rich HTML экрана: шорткоды превращаются в `<tg-emoji>` (или обычный символ, если премиум-набора нет).
func (s *Screen) html(v View, withPoster bool) string {
	return s.Emoji.Expand(richHTML(v, withPoster), emoji.HTML)
}
