package spa

import (
	"context"
	"errors"
	"os"
	"strings"
	"sync"
	"testing"
	"time"
	"unicode/utf8"

	"github.com/go-telegram/bot"
	"github.com/go-telegram/bot/models"
	"github.com/redis/go-redis/v9"

	"github.com/ametas/anime-digest/libs/go/emoji"
)

type fakeTG struct {
	mu       sync.Mutex
	next     int
	sent     []*bot.SendMessageParams
	photos   []*bot.SendPhotoParams
	edits    []*bot.EditMessageTextParams
	captions []*bot.EditMessageCaptionParams
	deleted  []int

	editErr, captionErr, photoErr, sendErr error
	richSent                               []*bot.SendRichMessageParams
	richErr                                error
	// ошибка правки именно rich-сообщений (в EditMessageText приходит p.RichMessage)
	richEditErr error
	// первая отправка/правка с MarkdownV2 отклоняется (разметка Telegram не разобрана)
	rejectMarkdown bool
}

func (t *fakeTG) id() int { t.next++; return 100 + t.next }

var errParse = errors.New("Bad Request: can't parse entities: Character '.' is reserved")

func (t *fakeTG) SendMessage(_ context.Context, p *bot.SendMessageParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.rejectMarkdown && p.ParseMode != "" {
		return nil, errParse
	}
	if t.sendErr != nil {
		return nil, t.sendErr
	}
	t.sent = append(t.sent, p)
	return &models.Message{ID: t.id()}, nil
}
func (t *fakeTG) SendRichMessage(_ context.Context, p *bot.SendRichMessageParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.richErr != nil {
		return nil, t.richErr
	}
	t.richSent = append(t.richSent, p)
	return &models.Message{ID: t.id(), RichMessage: &models.RichMessage{}}, nil
}
func (t *fakeTG) SendPhoto(_ context.Context, p *bot.SendPhotoParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.rejectMarkdown && p.ParseMode != "" {
		return nil, errParse
	}
	if t.photoErr != nil {
		return nil, t.photoErr
	}
	t.photos = append(t.photos, p)
	return &models.Message{ID: t.id(), Photo: []models.PhotoSize{{FileID: "small"}, {FileID: "big"}}}, nil
}
func (t *fakeTG) EditMessageText(_ context.Context, p *bot.EditMessageTextParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.rejectMarkdown && p.ParseMode != "" {
		return nil, errParse
	}
	if t.editErr != nil {
		return nil, t.editErr
	}
	if p.RichMessage != nil && t.richEditErr != nil {
		return nil, t.richEditErr
	}
	t.edits = append(t.edits, p)
	return &models.Message{ID: p.MessageID}, nil
}
func (t *fakeTG) EditMessageCaption(_ context.Context, p *bot.EditMessageCaptionParams) (*models.Message, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if t.rejectMarkdown && p.ParseMode != "" {
		return nil, errParse
	}
	if t.captionErr != nil {
		return nil, t.captionErr
	}
	t.captions = append(t.captions, p)
	return &models.Message{ID: p.MessageID, Photo: []models.PhotoSize{{FileID: "x"}}}, nil
}
func (t *fakeTG) DeleteMessage(_ context.Context, p *bot.DeleteMessageParams) (bool, error) {
	t.mu.Lock()
	defer t.mu.Unlock()
	t.deleted = append(t.deleted, p.MessageID)
	return true, nil
}

const chat = int64(42)

// newScreen — экран без Rich Messages (классический показ: текст, фото с подписью, MarkdownV2).
func newScreen() (*Screen, *fakeTG, *MemStore) {
	tg, st := &fakeTG{}, NewMemStore()
	return &Screen{TG: tg, Store: st, NoRich: true}, tg, st
}

// newRichScreen — экран с Rich Messages: так показывается всё.
func newRichScreen() (*Screen, *fakeTG, *MemStore) {
	s, tg, st := newScreen()
	s.NoRich = false
	return s, tg, st
}

func text(t string) View { return View{Text: t, Rows: [][]Button{{{Text: "ok", Data: "m"}}}} }
func photo(t string) View {
	return View{Text: t, Poster: "https://img/p.jpg", TitleID: 7, Rows: [][]Button{{{Text: "ok", Data: "m"}}}}
}

func TestFirstScreenIsSentThenEditedInPlaceAndRemembered(t *testing.T) {
	s, tg, st := newScreen()
	ctx := context.Background()
	ref := s.ShowLive(ctx, chat, text("меню"))
	if len(tg.sent) != 1 || ref.ID == 0 {
		t.Fatalf("первый экран отправляется: %+v", tg.sent)
	}
	if live, _ := st.Live(ctx, chat); live != ref {
		t.Errorf("живое сообщение запомнено: %+v", live)
	}
	// команда или текст пользователя правят то же сообщение
	ref2 := s.ShowLive(ctx, chat, text("список"))
	if len(tg.sent) != 1 || len(tg.edits) != 1 || tg.edits[0].MessageID != ref.ID || ref2.ID != ref.ID {
		t.Errorf("правка того же сообщения: sent=%d edits=%+v", len(tg.sent), tg.edits)
	}
	if len(tg.deleted) != 0 {
		t.Errorf("ничего не удаляется: %v", tg.deleted)
	}
}

func TestButtonOnAStaleMessageRemovesTheOldLiveScreen(t *testing.T) {
	s, tg, st := newScreen()
	ctx := context.Background()
	_ = st.SetLive(ctx, chat, Ref{ID: 500})
	ref := s.Show(ctx, chat, Ref{ID: 300}, text("экран")) // нажали кнопку на старом сообщении 300
	if len(tg.deleted) != 1 || tg.deleted[0] != 500 {
		t.Errorf("устаревший живой экран удаляется: %v", tg.deleted)
	}
	if live, _ := st.Live(ctx, chat); live != ref || ref.ID != 300 {
		t.Errorf("живым становится то сообщение, на котором нажали: %+v", live)
	}
}

func TestSwitchingBetweenTextAndPhotoReplacesTheMessageNotDuplicatesIt(t *testing.T) {
	s, tg, _ := newScreen()
	ctx := context.Background()
	r1 := s.ShowLive(ctx, chat, text("список"))
	r2 := s.ShowLive(ctx, chat, photo("карточка"))
	if len(tg.photos) != 1 || len(tg.deleted) != 1 || tg.deleted[0] != r1.ID || !r2.Photo {
		t.Fatalf("текст → фото: удалено старое, отправлено фото: photos=%d deleted=%v", len(tg.photos), tg.deleted)
	}
	r3 := s.ShowLive(ctx, chat, photo("карточка 2"))
	if len(tg.captions) != 1 || r3.ID != r2.ID {
		t.Errorf("фото → фото правит подпись: %+v", tg.captions)
	}
	r4 := s.ShowLive(ctx, chat, text("назад"))
	if len(tg.sent) != 2 || tg.deleted[len(tg.deleted)-1] != r3.ID || r4.Photo {
		t.Errorf("фото → текст: удалено фото, отправлен текст: sent=%d deleted=%v", len(tg.sent), tg.deleted)
	}
}

func TestPosterFileIDIsCachedAndABadPosterFallsBackToText(t *testing.T) {
	s, tg, st := newScreen()
	ctx := context.Background()
	s.ShowLive(ctx, chat, photo("a"))
	if id, _ := st.FileID(ctx, 7); id != "big" {
		t.Fatalf("file_id самого большого размера кешируется: %q", id)
	}
	s.ShowLive(ctx, chat, text("б"))
	s.ShowLive(ctx, chat, photo("в"))
	if got := tg.photos[1].Photo.(*models.InputFileString).Data; got != "big" {
		t.Errorf("повторно фото идёт по file_id: %q", got)
	}

	s2, tg2, st2 := newScreen()
	tg2.photoErr = errors.New("Bad Request: wrong file identifier/HTTP URL specified")
	s2.ShowLive(ctx, chat, photo("г"))
	if len(tg2.sent) != 1 || !strings.Contains(tg2.sent[0].Text, "г") {
		t.Errorf("запасная текстовая карточка: %+v", tg2.sent)
	}
	if bad, _ := st2.PosterBad(ctx, 7); !bad {
		t.Error("плохой постер запоминается")
	}
	tg2.photoErr = nil // если бы бот снова попробовал фото, оно бы отправилось
	s2.ShowLive(ctx, chat, text("д"))
	s2.ShowLive(ctx, chat, photo("е"))
	if len(tg2.photos) != 0 {
		t.Errorf("повторно фото не пробуем: %d", len(tg2.photos))
	}
}

func TestEditFailuresFallBackToANewMessageAndKeepOneScreen(t *testing.T) {
	s, tg, _ := newScreen()
	ctx := context.Background()
	r1 := s.ShowLive(ctx, chat, text("a"))
	tg.editErr = errors.New("Bad Request: message to edit not found")
	r2 := s.ShowLive(ctx, chat, text("б"))
	if r2.ID == r1.ID || len(tg.sent) != 2 || len(tg.deleted) != 1 || tg.deleted[0] != r1.ID {
		t.Errorf("правка не удалась: новое сообщение, старое убрано: r1=%v r2=%v deleted=%v", r1, r2, tg.deleted)
	}
	// «сообщение не изменено» — не ошибка
	tg.editErr = errors.New("Bad Request: message is not modified")
	r3 := s.Show(ctx, chat, r2, text("б"))
	if r3 != r2 || len(tg.sent) != 2 {
		t.Errorf("not modified: %+v", r3)
	}
}

func TestMarkdownRejectedByTelegramFallsBackToPlainText(t *testing.T) {
	s, tg, _ := newScreen()
	tg.rejectMarkdown = true
	ctx := context.Background()
	v := View{Text: CodeBlock("│ Название │") + "\n" + EscapeMarkdown("оценка 8.1"), Markdown: true, Plain: "│ Название │\nоценка 8.1"}
	s.ShowLive(ctx, chat, v)
	if len(tg.sent) != 1 || tg.sent[0].ParseMode != "" || tg.sent[0].Text != "│ Название │\nоценка 8.1" {
		t.Fatalf("запасной вариант без разметки: %+v", tg.sent)
	}
	// без явного Plain текст очищается от разметки сам
	s2, tg2, _ := newScreen()
	tg2.rejectMarkdown = true
	s2.ShowLive(ctx, chat, View{Text: "```\nтаблица\n```\nоценка 8\\.1", Markdown: true})
	if got := tg2.sent[0].Text; got != "таблица\nоценка 8.1" {
		t.Errorf("%q", got)
	}
	// правка подписи и текста тоже
	r := s.ShowLive(ctx, chat, v)
	s.Show(ctx, chat, r, v)
	if len(tg.edits) != 2 || tg.edits[0].ParseMode != "" || tg.edits[1].ParseMode != "" {
		t.Errorf("правка текста: %+v", tg.edits)
	}
}

func TestMarkdownIsSentWithParseModeWhenAccepted(t *testing.T) {
	s, tg, _ := newScreen()
	s.ShowLive(context.Background(), chat, View{Text: CodeBlock("a"), Markdown: true})
	if tg.sent[0].ParseMode != models.ParseModeMarkdown {
		t.Errorf("%q", tg.sent[0].ParseMode)
	}
}

func TestPushSendsANewMessageAndReplacesTheLiveOne(t *testing.T) {
	s, tg, st := newScreen()
	ctx := context.Background()
	old := s.ShowLive(ctx, chat, text("экран"))
	ref := s.Push(ctx, chat, text("оплата прошла"))
	if len(tg.sent) != 2 || len(tg.edits) != 0 || len(tg.deleted) != 1 || tg.deleted[0] != old.ID {
		t.Fatalf("новое сообщение вместо правки: sent=%d edits=%d deleted=%v", len(tg.sent), len(tg.edits), tg.deleted)
	}
	if live, _ := st.Live(ctx, chat); live != ref || ref.ID == old.ID {
		t.Errorf("живым стало новое: %+v", live)
	}
}

func TestForgetDeletesUserMessagesAndIgnoresZero(t *testing.T) {
	s, tg, _ := newScreen()
	s.Forget(context.Background(), chat, 0)
	s.Forget(context.Background(), chat, 55)
	if len(tg.deleted) != 1 || tg.deleted[0] != 55 {
		t.Errorf("%v", tg.deleted)
	}
}

func TestMarkdownEscapingCoversEveryReservedCharacter(t *testing.T) {
	in := "_*[]()~`>#+-=|{}.!\\ обычный текст"
	out := EscapeMarkdown(in)
	for _, c := range "_*[]()~`>#+-=|{}.!\\" {
		if !strings.Contains(out, "\\"+string(c)) {
			t.Errorf("не экранирован %q: %s", c, out)
		}
	}
	if !strings.HasSuffix(out, " обычный текст") {
		t.Errorf("обычный текст не меняется: %s", out)
	}
	if got := StripMarkdown(out); got != in {
		t.Errorf("Strip(Escape(x)) = %q, want %q", got, in)
	}
	block := CodeBlock("a`b\\c")
	if block != "```\na\\`b\\\\c\n```" {
		t.Errorf("%q", block)
	}
}

func TestFitTextAndTruncateAreRuneAndUTF16Safe(t *testing.T) {
	if got := Truncate("абвгде", 4); got != "абв…" {
		t.Errorf("%q", got)
	}
	long := strings.Repeat("😀", 700)
	got := FitText(long, 1024)
	if UTF16Len(got) > 1024 || !utf8.ValidString(got) || !strings.HasSuffix(got, "…") {
		t.Errorf("%d", UTF16Len(got))
	}
	if FitText("коротко", 1024) != "коротко" {
		t.Error("короткий текст не меняется")
	}
}

func TestRedisStoreRoundTrips(t *testing.T) {
	url := os.Getenv("TEST_REDIS_URL")
	if url == "" {
		t.Skip("TEST_REDIS_URL не задан")
	}
	opts, err := redis.ParseURL(url)
	if err != nil {
		t.Fatal(err)
	}
	c := redis.NewClient(opts)
	defer c.Close()
	st := RedisStore{C: c, Prefix: "spatest:" + strings.ReplaceAll(t.Name(), "/", "_") + ":"}
	ctx := context.Background()
	if ref, err := st.Live(ctx, 1); err != nil || ref != (Ref{}) {
		t.Fatalf("пусто: %+v %v", ref, err)
	}
	want := Ref{ID: 77, Photo: true}
	if err := st.SetLive(ctx, 1, want); err != nil {
		t.Fatal(err)
	}
	if got, _ := st.Live(ctx, 1); got != want {
		t.Errorf("%+v", got)
	}
	_ = st.SetFileID(ctx, 5, "fid")
	if id, _ := st.FileID(ctx, 5); id != "fid" {
		t.Errorf("%q", id)
	}
	if bad, _ := st.PosterBad(ctx, 5); bad {
		t.Error("постер не помечен плохим")
	}
	_ = st.MarkPosterBad(ctx, 5)
	if bad, _ := st.PosterBad(ctx, 5); !bad {
		t.Error("помечен плохим")
	}
	c.Del(ctx, st.Prefix+"spa:live:1", st.Prefix+"fid:5", st.Prefix+"badposter:5")
}

func rich(body string) View {
	return View{Text: "запасной " + body, Rich: body, Poster: "https://img/p.jpg", TitleID: 7, Rows: [][]Button{{{Text: "ok", Data: "m"}}}}
}

func TestRichScreenIsSentWithPosterAndKeyboardThenEditedInPlace(t *testing.T) {
	s, tg, st := newRichScreen()
	ctx := context.Background()
	r1 := s.ShowLive(ctx, chat, rich("<table bordered></table>"))
	if len(tg.richSent) != 1 || len(tg.sent) != 0 || len(tg.photos) != 0 || !r1.Rich {
		t.Fatalf("rich вместо фото и текста: rich=%d sent=%d photos=%d ref=%+v", len(tg.richSent), len(tg.sent), len(tg.photos), r1)
	}
	got := tg.richSent[0]
	if got.RichMessage.HTML != `<img src="https://img/p.jpg"/><table bordered></table>` || got.ReplyMarkup == nil {
		t.Errorf("постер первым блоком, клавиатура приложена: %+v", got)
	}
	if live, _ := st.Live(ctx, chat); live != r1 {
		t.Errorf("живое сообщение запомнено вместе с видом: %+v", live)
	}
	r2 := s.ShowLive(ctx, chat, rich("<p>2</p>"))
	if len(tg.richSent) != 1 || len(tg.edits) != 1 || tg.edits[0].RichMessage == nil || tg.edits[0].MessageID != r1.ID || r2 != r1 {
		t.Errorf("rich правится на месте: %+v", tg.edits)
	}
	if len(tg.deleted) != 0 {
		t.Errorf("ничего не удаляется: %v", tg.deleted)
	}
}

func TestEveryScreenIsARichMessageAndTextEditsIntoRichInPlace(t *testing.T) {
	s, tg, _ := newRichScreen()
	ctx := context.Background()
	// обычный экран без вёрстки тоже идёт Rich Message: абзацы и переводы строк
	r1 := s.ShowLive(ctx, chat, View{Text: "Заголовок\nстрока 2\n\nАбзац <b> & «x»", Rows: [][]Button{{{Text: "ok", Data: "m"}}}})
	if len(tg.richSent) != 1 || len(tg.sent) != 0 || !r1.Rich {
		t.Fatalf("текстовый экран — rich: rich=%d sent=%d", len(tg.richSent), len(tg.sent))
	}
	if got := tg.richSent[0].RichMessage.HTML; got != "<p>Заголовок<br>строка 2</p><p>Абзац &lt;b&gt; &amp; «x»</p>" {
		t.Errorf("вёрстка из текста: %s", got)
	}
	// старое обычное сообщение (до перехода на rich) правится в rich на месте
	old := Ref{ID: 900}
	r2 := s.Show(ctx, chat, old, text("список"))
	if r2.ID != 900 || !r2.Rich || len(tg.edits) != 1 || tg.edits[0].RichMessage == nil {
		t.Errorf("текст → rich правкой: %+v %+v", r2, tg.edits)
	}
	// фото в rich не правится: заменяется новым сообщением
	r3 := s.Show(ctx, chat, Ref{ID: 901, Photo: true}, text("назад"))
	if r3.ID == 901 || len(tg.richSent) != 2 || tg.deleted[len(tg.deleted)-1] != 901 {
		t.Errorf("фото → rich заменой: %+v deleted=%v", r3, tg.deleted)
	}
}

func TestMarkdownScreenIsShownAsPlainTextInRich(t *testing.T) {
	s, tg, _ := newRichScreen()
	s.ShowLive(context.Background(), chat, View{Text: "```\nтаблица\n```\nоценка 8\\.1", Markdown: true, Plain: "таблица\nоценка 8.1"})
	if got := tg.richSent[0].RichMessage.HTML; got != "<p>таблица<br>оценка 8.1</p>" {
		t.Errorf("%s", got)
	}
}

func TestRichFromTextEscapesAndSplitsParagraphs(t *testing.T) {
	cases := map[string]string{
		"":                  "",
		"a":                 "<p>a</p>",
		"a\nb":              "<p>a<br>b</p>",
		"a\n\n\n\nb":        "<p>a</p><p>b</p>",
		"  a < b & \"c\"  ": "<p>a &lt; b &amp; &quot;c&quot;</p>",
		"a  \nb":            "<p>a<br>b</p>",
	}
	for in, want := range cases {
		if got := RichFromText(in); got != want {
			t.Errorf("RichFromText(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestUpdateEditsInPlaceAndNeverSendsANewMessage(t *testing.T) {
	s, tg, _ := newRichScreen()
	ctx := context.Background()
	ref := s.Update(ctx, chat, Ref{ID: 50, Rich: true}, text("прогресс 1"))
	if ref != (Ref{ID: 50, Rich: true}) || len(tg.edits) != 1 || tg.edits[0].RichMessage == nil {
		t.Fatalf("rich-правка: %+v %+v", ref, tg.edits)
	}
	// сообщение удалено: правка не удалась, новое не отправляется
	tg.editErr = errors.New("Bad Request: message to edit not found")
	if got := s.Update(ctx, chat, Ref{ID: 50, Rich: true}, text("прогресс 2")); got != (Ref{}) || len(tg.sent)+len(tg.richSent) != 0 {
		t.Errorf("не плодит сообщения: %+v sent=%d rich=%d", got, len(tg.sent), len(tg.richSent))
	}
	// без rich обычное сообщение правится текстом; фото не правится
	s2, tg2, _ := newScreen()
	if got := s2.Update(ctx, chat, Ref{ID: 7}, text("x")); got.ID != 7 || len(tg2.edits) != 1 || tg2.edits[0].RichMessage != nil {
		t.Errorf("текстовая правка: %+v", tg2.edits)
	}
	if got := s2.Update(ctx, chat, Ref{ID: 7, Photo: true}, text("x")); got != (Ref{}) {
		t.Errorf("фото не правится: %+v", got)
	}
	if got := s2.Update(ctx, chat, Ref{ID: 8, Rich: true}, text("x")); got != (Ref{}) {
		t.Errorf("rich обычным текстом не правится: %+v", got)
	}
}

func TestRichFailureFallsBackToTheClassicScreenAndNeverLeavesNone(t *testing.T) {
	s, tg, st := newRichScreen()
	tg.richErr = errors.New("Not Found: method not found")
	ctx := context.Background()
	ref := s.ShowLive(ctx, chat, rich("<p>1</p>"))
	// запасной экран — фото с подписью (постер есть)
	if len(tg.photos) != 1 || ref.Rich || ref.ID == 0 {
		t.Fatalf("запасной экран показан: photos=%d sent=%d ref=%+v", len(tg.photos), len(tg.sent), ref)
	}
	if live, _ := st.Live(ctx, chat); live != ref {
		t.Errorf("%+v", live)
	}
}

func TestRichPosterFailureRetriesWithoutThePoster(t *testing.T) {
	s, tg, st := newRichScreen()
	ctx := context.Background()
	// первая отправка (с постером) отклоняется, вторая (без постера) проходит
	orig := &flakyRich{fakeTG: tg, failFirst: true}
	s.TG = orig
	s.ShowLive(ctx, chat, rich("<p>x</p>"))
	if len(orig.bodies) != 2 || !strings.HasPrefix(orig.bodies[0], "<img") || strings.HasPrefix(orig.bodies[1], "<img") {
		t.Fatalf("повтор без постера: %q", orig.bodies)
	}
	if bad, _ := st.PosterBad(ctx, 7); !bad {
		t.Error("постер помечен плохим")
	}
	s.ShowLive(ctx, chat, text("x"))
	s.ShowLive(ctx, chat, rich("<p>y</p>"))
	if last := orig.bodies[len(orig.bodies)-1]; strings.HasPrefix(last, "<img") {
		t.Errorf("плохой постер больше не ставится: %q", last)
	}
}

type flakyRich struct {
	*fakeTG
	failFirst bool
	bodies    []string
}

func (f *flakyRich) SendRichMessage(ctx context.Context, p *bot.SendRichMessageParams) (*models.Message, error) {
	f.bodies = append(f.bodies, p.RichMessage.HTML)
	if f.failFirst {
		f.failFirst = false
		return nil, errors.New("Bad Request: failed to get HTTP URL content")
	}
	return f.fakeTG.SendRichMessage(ctx, p)
}

func TestRichEditFailureSendsANewMessageThenRemovesTheOldOne(t *testing.T) {
	s, tg, _ := newRichScreen()
	s.Gate = &RichGate{}
	ctx := context.Background()
	r1 := s.ShowLive(ctx, chat, rich("<p>1</p>"))
	tg.richEditErr = errors.New("Bad Request: text is empty")
	r2 := s.ShowLive(ctx, chat, rich("<p>2</p>"))
	if len(tg.richSent) != 2 || r2.ID == r1.ID || len(tg.deleted) != 1 || tg.deleted[0] != r1.ID {
		t.Fatalf("правка не вышла: новое сообщение, старое убрано: sent=%d deleted=%v", len(tg.richSent), tg.deleted)
	}
	// одиночный сбой правки не отключает правку: следующий экран снова правится на месте
	tg.richEditErr = nil
	before := len(tg.edits)
	r3 := s.ShowLive(ctx, chat, rich("<p>3</p>"))
	if len(tg.richSent) != 2 || len(tg.edits) != before+1 || r3.ID != r2.ID {
		t.Errorf("после одиночного сбоя правка работает: sent=%d edits=%d (было %d) r3=%v r2=%v", len(tg.richSent), len(tg.edits), before, r3, r2)
	}
}

func TestRichEditIsPausedOnlyAfterRepeatedEditFailuresAndResumes(t *testing.T) {
	now := time.Now()
	s, tg, _ := newRichScreen()
	s.Gate = &RichGate{now: func() time.Time { return now }}
	ctx := context.Background()
	s.ShowLive(ctx, chat, rich("<p>0</p>"))
	tg.richEditErr = errors.New("Bad Request: text is empty")
	for i := 0; i < richEditFailuresToPause; i++ {
		s.ShowLive(ctx, chat, rich("<p>x</p>"))
	}
	// пауза правки: экран идёт новым сообщением, неудачная правка не пробуется
	before := len(tg.edits)
	s.ShowLive(ctx, chat, rich("<p>y</p>"))
	if len(tg.edits) != before {
		t.Fatalf("пока пауза правки, её не пробуем: %d -> %d", before, len(tg.edits))
	}
	tg.richEditErr = nil
	now = now.Add(richEditPause + time.Second)
	before = len(tg.edits)
	s.ShowLive(ctx, chat, rich("<p>z</p>"))
	if len(tg.edits) != before+1 {
		t.Errorf("после паузы правка снова пробуется: %d -> %d", before, len(tg.edits))
	}
	// удавшаяся правка сбрасывает счётчик: два сбоя, успех, два сбоя — паузы нет
	tg.richEditErr = errors.New("Bad Request: boom")
	s.ShowLive(ctx, chat, rich("<p>a</p>"))
	s.ShowLive(ctx, chat, rich("<p>b</p>"))
	tg.richEditErr = nil
	s.ShowLive(ctx, chat, rich("<p>c</p>"))
	tg.richEditErr = errors.New("Bad Request: boom")
	s.ShowLive(ctx, chat, rich("<p>d</p>"))
	s.ShowLive(ctx, chat, rich("<p>e</p>"))
	tg.richEditErr = nil
	before = len(tg.edits)
	s.ShowLive(ctx, chat, rich("<p>f</p>"))
	if len(tg.edits) != before+1 {
		t.Errorf("успех между сбоями сбрасывает счётчик, паузы нет: %d -> %d", before, len(tg.edits))
	}
}

func TestRichIsPausedAfterRepeatedFailuresAndResumes(t *testing.T) {
	now := time.Now()
	gate := &RichGate{now: func() time.Time { return now }}
	s, tg, _ := newRichScreen()
	s.Gate = gate
	tg.richErr = errors.New("boom")
	ctx := context.Background()
	for i := 0; i < richFailuresToPause; i++ {
		s.ShowLive(ctx, chat, rich("<p>x</p>"))
	}
	tg.richErr = nil
	s.ShowLive(ctx, chat, rich("<p>x</p>"))
	if len(tg.richSent) != 0 {
		t.Fatalf("пока пауза, rich не пробуется: %d", len(tg.richSent))
	}
	now = now.Add(richPause + time.Second)
	s.ShowLive(ctx, chat, rich("<p>x</p>"))
	if len(tg.richSent) != 1 {
		t.Errorf("после паузы rich снова работает: %d", len(tg.richSent))
	}
}

func TestNoRichSwitchUsesTheClassicScreen(t *testing.T) {
	s, tg, _ := newScreen()
	s.NoRich = true
	s.ShowLive(context.Background(), chat, rich("<p>x</p>"))
	if len(tg.richSent) != 0 || len(tg.photos) != 1 {
		t.Errorf("rich=%d photos=%d", len(tg.richSent), len(tg.photos))
	}
}

func TestRichTableAndEscaping(t *testing.T) {
	got := RichTable([]RichCell{{Text: `Re:Zero <b> & "x"`, Colspan: 3, Bold: true}}, []RichCell{{Text: "ТВ"}, {Text: "2020"}, {Text: "24 эп."}})
	want := `<table bordered><tr><td colspan="3" align="center"><b>Re:Zero &lt;b&gt; &amp; &quot;x&quot;</b></td></tr>` +
		`<tr><td align="center">ТВ</td><td align="center">2020</td><td align="center">24 эп.</td></tr></table>`
	if got != want {
		t.Errorf("\n%s\n%s", got, want)
	}
	if RichParagraph("a < b") != "<p>a &lt; b</p>" {
		t.Error(RichParagraph("a < b"))
	}
}

func TestRichRefSurvivesRedisEncodingKinds(t *testing.T) {
	m := NewMemStore()
	_ = m.SetLive(context.Background(), 1, Ref{ID: 5, Rich: true})
	if got, _ := m.Live(context.Background(), 1); got != (Ref{ID: 5, Rich: true}) {
		t.Errorf("%+v", got)
	}
	if got := RefOf(&models.Message{ID: 9, RichMessage: &models.RichMessage{}}); got != (Ref{ID: 9, Rich: true}) {
		t.Errorf("%+v", got)
	}
}

func TestRichTableHeaderLeftAlignAndLineBreaks(t *testing.T) {
	got := RichTable([]RichCell{{Text: "Заметка", Header: true, Colspan: 2, Align: "right"}}, []RichCell{{Text: "строка 1\nстрока <2>", Align: "left"}})
	want := `<table bordered><tr><th>Заметка</th></tr><tr><td align="left">строка 1<br>строка &lt;2&gt;</td></tr></table>`
	if got != want {
		t.Errorf("\n%s\n%s", got, want)
	}
}

func TestRichButtonsAndStyles(t *testing.T) {
	got := RichButtons("center", Button{Text: "−1", Data: "p:7:0"}, Button{Text: `A "b"`, Data: "x", Style: "danger"}, Button{Text: "Сайт", URL: "https://x.test/?a=1&b=2"})
	want := `<tg-button-row align="center"><tg-button type="callback_data" data="p:7:0">−1</tg-button>` +
		`<tg-button type="callback_data" data="x" style="danger">A &quot;b&quot;</tg-button>` +
		`<tg-button type="url" url="https://x.test/?a=1&amp;b=2">Сайт</tg-button></tg-button-row>`
	if got != want {
		t.Errorf("\n%s\n%s", got, want)
	}
	if RichButtons("left") != "" {
		t.Error("пустой ряд не рисуется")
	}
	m := View{Rows: [][]Button{{{Text: "Удалить", Data: "d", Style: "danger"}}}}.Markup()
	if m.InlineKeyboard[0][0].Style != "danger" {
		t.Errorf("стиль кнопки клавиатуры: %+v", m.InlineKeyboard[0][0])
	}
}

func TestInlineButtonsAreInTheBodyWithRichAndOnTheKeyboardWithoutIt(t *testing.T) {
	v := View{Text: "t", Rich: "<p>t</p>" + RichButtons("center", Button{Text: "+1", Data: "p"}),
		Inline: [][]Button{{{Text: "+1", Data: "p"}}}, Rows: [][]Button{{{Text: "Меню", Data: "m"}}}}
	// rich: клавиатура — только Rows, +1 лежит в тексте
	s, tg, _ := newRichScreen()
	s.ShowLive(context.Background(), chat, v)
	mk, _ := tg.richSent[0].ReplyMarkup.(*models.InlineKeyboardMarkup)
	if mk == nil || len(mk.InlineKeyboard) != 1 || mk.InlineKeyboard[0][0].CallbackData != "m" {
		t.Fatalf("клавиатура rich: %+v", mk)
	}
	// без rich: +1 первым рядом клавиатуры
	s2, tg2, _ := newScreen()
	s2.ShowLive(context.Background(), chat, v)
	mk2, _ := tg2.sent[0].ReplyMarkup.(*models.InlineKeyboardMarkup)
	if mk2 == nil || len(mk2.InlineKeyboard) != 2 || mk2.InlineKeyboard[0][0].CallbackData != "p" {
		t.Fatalf("клавиатура без rich: %+v", mk2)
	}
}

func TestRichCellWithAButtonAndClassicOnlyRows(t *testing.T) {
	got := RichTable([]RichCell{{Text: "Статус", Bold: true}, {Text: "Смотрю"}, {HTML: RichInlineButton(Button{Text: "✏️", Data: "sm:7"})}},
		[]RichCell{{Text: "Заметка", Header: true, HTML: RichInlineButton(Button{Text: "✏️", Data: "nt:7"})}})
	want := `<table bordered><tr><td align="center"><b>Статус</b></td><td align="center">Смотрю</td><td align="center"><tg-button type="callback_data" data="sm:7">✏️</tg-button></td></tr>` +
		`<tr><th>Заметка <tg-button type="callback_data" data="nt:7">✏️</tg-button></th></tr></table>`
	if got != want {
		t.Errorf("\n%s\n%s", got, want)
	}
	v := View{Inline: [][]Button{{{Text: "a", Data: "a"}}}, ClassicOnly: [][]Button{{{Text: "b", Data: "b"}}}, Rows: [][]Button{{{Text: "c", Data: "c"}}}}
	if m := v.Markup(); len(m.InlineKeyboard) != 3 || m.InlineKeyboard[1][0].CallbackData != "b" {
		t.Errorf("обычная клавиатура: %+v", m)
	}
	if m := v.RichMarkup(); len(m.InlineKeyboard) != 1 || m.InlineKeyboard[0][0].CallbackData != "c" {
		t.Errorf("клавиатура rich — только Rows: %+v", m)
	}
}

func TestTruncateMiddleKeepsTheEndThatTellsSeasonsApart(t *testing.T) {
	long := "Tensei shitara Slime Datta Ken 2nd Season Part 2"
	got := TruncateMiddle(long, 30)
	if n := len([]rune(got)); n > 30 {
		t.Errorf("не длиннее 30 рун: %d %q", n, got)
	}
	if !strings.HasSuffix(got, "Part 2") || !strings.HasPrefix(got, "Tensei shitara") || !strings.Contains(got, "…") {
		t.Errorf("начало и конец на месте, многоточие посередине: %q", got)
	}
	if short := "Cowboy Bebop"; TruncateMiddle(short, 30) != short {
		t.Error("короткое не меняется")
	}
	// слишком малая ширина: обычное усечение, без паники на многобайтных рунах
	if got := TruncateMiddle("Поднятие уровня в одиночку", 5); len([]rune(got)) > 5 {
		t.Errorf("узкая ширина: %q", got)
	}
}

// ---------- эмодзи ----------

func premiumLib(t *testing.T) *emoji.Library {
	t.Helper()
	l := emoji.New("tgiosicons", func(context.Context, string) ([]emoji.Item, error) {
		return []emoji.Item{{Emoji: "🏠", ID: "111"}, {Emoji: "🔔", ID: "333"}}, nil
	}, nil)
	if err := l.Load(context.Background()); err != nil {
		t.Fatal(err)
	}
	return l
}

func emojiView() View {
	return View{
		Text: ":home: Главная и :stats: цифры",
		Rows: [][]Button{{{Text: ":home: Меню", Data: "m"}, {Text: "📊 Итоги", Data: "st"}}, {{Text: "🔔 Звонок", Data: "n"}}},
	}
}

func TestPremiumEmojiBecomeButtonIconsAndTgEmojiInRichText(t *testing.T) {
	s, tg, _ := newRichScreen()
	s.Emoji = premiumLib(t)
	s.ShowLive(context.Background(), chat, emojiView())
	if len(tg.richSent) != 1 {
		t.Fatalf("rich не отправлен: %d", len(tg.richSent))
	}
	html := tg.richSent[0].RichMessage.HTML
	if !strings.Contains(html, `<tg-emoji emoji-id="111">🏠</tg-emoji> Главная и 📊 цифры`) {
		t.Errorf("в тексте — премиум там, где он есть, и символ там, где его нет: %s", html)
	}
	kb := tg.richSent[0].ReplyMarkup.(*models.InlineKeyboardMarkup).InlineKeyboard
	got := [][2]string{{kb[0][0].Text, kb[0][0].IconCustomEmojiID}, {kb[0][1].Text, kb[0][1].IconCustomEmojiID}, {kb[1][0].Text, kb[1][0].IconCustomEmojiID}}
	want := [][2]string{{"Меню", "111"}, {"📊 Итоги", ""}, {"Звонок", "333"}}
	for i := range want {
		if got[i] != want[i] {
			t.Errorf("кнопка %d: %v, ждали %v", i, got[i], want[i])
		}
	}
}

func TestWithoutAPremiumSetEverythingIsAPlainSymbolInRichAndClassic(t *testing.T) {
	for _, lib := range []*emoji.Library{nil, emoji.New("", nil, nil)} {
		s, tg, _ := newRichScreen()
		s.Emoji = lib
		s.ShowLive(context.Background(), chat, emojiView())
		html := tg.richSent[0].RichMessage.HTML
		if strings.Contains(html, "tg-emoji") || !strings.Contains(html, "🏠 Главная и 📊 цифры") {
			t.Errorf("rich: %s", html)
		}
		for _, r := range tg.richSent[0].ReplyMarkup.(*models.InlineKeyboardMarkup).InlineKeyboard {
			for _, b := range r {
				if b.IconCustomEmojiID != "" || strings.Contains(b.Text, ":") {
					t.Errorf("кнопка без иконки и без шорткода: %+v", b)
				}
			}
		}
		c, ctg, _ := newScreen() // классический режим (NoRich)
		c.Emoji = lib
		c.ShowLive(context.Background(), chat, emojiView())
		var text string
		if len(ctg.sent) > 0 {
			text = ctg.sent[0].Text
		}
		if text != "🏠 Главная и 📊 цифры" {
			t.Errorf("классический текст: %q", text)
		}
	}
}

func TestClassicMessagesGetPlainSymbolsAndButtonIconsEvenWithAPremiumSet(t *testing.T) {
	s, tg, _ := newScreen()
	s.Emoji = premiumLib(t)
	s.ShowLive(context.Background(), chat, emojiView())
	if len(tg.sent) != 1 || strings.Contains(tg.sent[0].Text, "tg-emoji") || tg.sent[0].Text != "🏠 Главная и 📊 цифры" {
		t.Fatalf("в обычном тексте нет тегов: %+v", tg.sent)
	}
	kb := tg.sent[0].ReplyMarkup.(*models.InlineKeyboardMarkup).InlineKeyboard
	if kb[0][0].IconCustomEmojiID != "111" || kb[0][0].Text != "Меню" {
		t.Errorf("иконка кнопки работает и в обычном сообщении: %+v", kb[0][0])
	}
	// Prepare — для уведомлений мимо Screen
	p := s.Prepare(emojiView())
	if p.Text != "🏠 Главная и 📊 цифры" || p.Rows[0][0].Icon != "111" {
		t.Errorf("%+v", p)
	}
}

func TestRichBoldParagraphEscapesText(t *testing.T) {
	if got := RichBoldParagraph("A <b> & :book:"); got != "<p><b>A &lt;b&gt; &amp; :book:</b></p>" {
		t.Errorf("%s", got)
	}
}
