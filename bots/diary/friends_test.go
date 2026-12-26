package main

import (
	"context"
	"errors"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
)

// Тесты временной заглушки друзей: логики приватности здесь нет (она в API), проверяем, что бот показывает ответ API как есть,
// не хранит данные друга, не раскрывает причин отказа приглашения и не выходит за лимиты Telegram.

type fakeFriends struct {
	mu              sync.Mutex
	list            apiclient.FriendList
	shares          []apiclient.IncomingShare
	diary           *apiclient.FriendDiary
	lastDiaryStatus *apiclient.Status
	calls           []string
	err             map[string]error
	previews        int
	settings        apiclient.FriendSettings
	unnamed         []int64
	names           []apiclient.TelegramName
}

func (f *fakeFriends) rec(c string) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.calls = append(f.calls, c)
	return f.err[strings.SplitN(c, ":", 2)[0]]
}

func (f *fakeFriends) called(prefix string) int {
	f.mu.Lock()
	defer f.mu.Unlock()
	n := 0
	for _, c := range f.calls {
		if strings.HasPrefix(c, prefix) {
			n++
		}
	}
	return n
}

func (f *fakeAPI) friends() *fakeFriends {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.fr == nil {
		f.fr = &fakeFriends{err: map[string]error{}}
	}
	return f.fr
}

func (f *fakeAPI) Friends(context.Context) (*apiclient.FriendList, error) {
	fr := f.friends()
	if err := fr.rec("Friends"); err != nil {
		return nil, err
	}
	l := fr.list
	return &l, nil
}

func (f *fakeAPI) Friend(_ context.Context, id int64) (*apiclient.FriendItem, error) {
	fr := f.friends()
	if err := fr.rec("Friend"); err != nil {
		return nil, err
	}
	for _, it := range fr.list.Items {
		if it.LinkId == id {
			c := it
			return &c, nil
		}
	}
	return nil, &apiclient.APIError{Status: 404, Code: "not_found"}
}

func (f *fakeAPI) FriendRemove(_ context.Context, id int64) error { return f.friends().rec("Remove") }
func (f *fakeAPI) FriendBlock(_ context.Context, id int64) error  { return f.friends().rec("Block") }

func (f *fakeAPI) FriendSettings(context.Context) (*apiclient.FriendSettings, error) {
	fr := f.friends()
	if err := fr.rec("Settings"); err != nil {
		return nil, err
	}
	fr.mu.Lock()
	defer fr.mu.Unlock()
	st := fr.settings
	return &st, nil
}

func (f *fakeAPI) FriendSettingsPut(_ context.Context, alias *string, accept bool, level *apiclient.Level) (*apiclient.FriendSettings, error) {
	fr := f.friends()
	call := "SettingsPut:accept=" + map[bool]string{true: "1", false: "0"}[accept]
	if level != nil {
		call += ":level=" + string(*level)
	}
	if alias != nil {
		call += ":alias=" + *alias
	}
	if err := fr.rec(call); err != nil {
		return nil, err
	}
	fr.mu.Lock()
	defer fr.mu.Unlock()
	fr.settings.Alias, fr.settings.AcceptShares = alias, accept
	if level != nil {
		fr.settings.DefaultLevel = *level
	}
	st := fr.settings
	return &st, nil
}

func (f *fakeAPI) FriendsUnnamed(context.Context) ([]int64, error) {
	fr := f.friends()
	if err := fr.rec("Unnamed"); err != nil {
		return nil, err
	}
	fr.mu.Lock()
	defer fr.mu.Unlock()
	return append([]int64(nil), fr.unnamed...), nil
}

// FriendsNamesPut: как API — имена получают те, кто был безымянным; список друзей обновляется, безымянные пропадают.
func (f *fakeAPI) FriendsNamesPut(_ context.Context, names []apiclient.TelegramName) (int64, error) {
	fr := f.friends()
	if err := fr.rec("NamesPut"); err != nil {
		return 0, err
	}
	fr.mu.Lock()
	defer fr.mu.Unlock()
	fr.names = append(fr.names, names...)
	saved := int64(0)
	for _, n := range names {
		for i, id := range fr.unnamed {
			if id == n.TelegramId {
				fr.unnamed = append(fr.unnamed[:i], fr.unnamed[i+1:]...)
				saved++
				break
			}
		}
	}
	return saved, nil
}

func (f *fakeAPI) FriendPrefs(ctx context.Context, id int64, level *apiclient.PrefLevel, accept *bool) (*apiclient.FriendItem, error) {
	fr := f.friends()
	call := "Prefs"
	if level != nil {
		call += ":level=" + string(*level)
	}
	if accept != nil {
		call += ":accept=" + map[bool]string{true: "1", false: "0"}[*accept]
	}
	if err := fr.rec(call); err != nil {
		return nil, err
	}
	fr.mu.Lock()
	for i := range fr.list.Items {
		if fr.list.Items[i].LinkId == id {
			if level != nil {
				fr.list.Items[i].IShowCustom = *level != apiclient.PrefLevelInherit
				if *level != apiclient.PrefLevelInherit {
					fr.list.Items[i].IShow = apiclient.Level(*level)
				}
			}
			if accept != nil {
				fr.list.Items[i].AcceptShares = *accept
			}
		}
	}
	fr.mu.Unlock()
	return f.Friend(ctx, id)
}

func (f *fakeAPI) FriendDiary(_ context.Context, id int64, media apiclient.MediaType, status *apiclient.Status, cursor string, limit int64) (*apiclient.FriendDiary, error) {
	f.section("FriendDiary", media)
	fr := f.friends()
	if err := fr.rec("Diary"); err != nil {
		return nil, err
	}
	fr.lastDiaryStatus = status
	return fr.diary, nil
}

func (f *fakeAPI) FriendInviteCreate(context.Context) (*apiclient.InviteCreated, error) {
	if err := f.friends().rec("InviteCreate"); err != nil {
		return nil, err
	}
	return &apiclient.InviteCreated{Code: "abcdefghijklmnop", Id: 1, MaxUses: 1}, nil
}

func (f *fakeAPI) FriendInvitePreview(_ context.Context, code string) (*apiclient.InvitePreview, error) {
	if err := f.friends().rec("Preview:" + code); err != nil {
		return nil, err
	}
	return &apiclient.InvitePreview{InviterName: "Аня"}, nil
}

func (f *fakeAPI) FriendInviteAccept(_ context.Context, code string) (*apiclient.AcceptResult, error) {
	if err := f.friends().rec("Accept:" + code); err != nil {
		return nil, err
	}
	return &apiclient.AcceptResult{LinkId: 77, Created: true}, nil
}

func (f *fakeAPI) ShareSend(_ context.Context, link, title int64) (*apiclient.SendResult, error) {
	if err := f.friends().rec("Send"); err != nil {
		return nil, err
	}
	return &apiclient.SendResult{ShareId: 5, Created: true}, nil
}

func (f *fakeAPI) SharesIncoming(context.Context) ([]apiclient.IncomingShare, error) {
	fr := f.friends()
	if err := fr.rec("Incoming"); err != nil {
		return nil, err
	}
	return fr.shares, nil
}

func (f *fakeAPI) ShareAccept(_ context.Context, id int64) (*apiclient.ShareAcceptResult, error) {
	if err := f.friends().rec("ShareAccept"); err != nil {
		return nil, err
	}
	return &apiclient.ShareAcceptResult{TitleId: 9, Added: true}, nil
}

func (f *fakeAPI) ShareDecline(_ context.Context, id int64) error {
	return f.friends().rec("ShareDecline")
}

func notFound() error { return &apiclient.APIError{Status: 404, Code: "not_found"} }

func friendsBot() *testBot {
	b := newTestBot()
	b.dedup = newMemDedup()
	b.dubs.gap = time.Millisecond
	fr := b.api.friends()
	fr.list = apiclient.FriendList{Used: 1, Items: []apiclient.FriendItem{
		{LinkId: 11, Name: "Боря", IShow: apiclient.LevelNone, TheyShow: apiclient.LevelList, AcceptShares: true},
	}}
	return b
}

func inviteCtx(b *testBot, code string) context.Context {
	s := &botmw.Session{TelegramID: testUser, ChatID: testUser, Lang: "ru", RequestID: "req-test", IsStart: true,
		Start: botmw.StartParams{Invite: code}}
	return botmw.ContextWithSession(apiclient.WithUser(context.Background(), testUser), s)
}

func TestFriendScreensRespectTelegramLimitsAndNeverShowRawKeys(t *testing.T) {
	long := strings.Repeat("Очень длинное имя ", 10)
	list := &apiclient.FriendList{Used: 2, Limit: p(int64(10)), Items: []apiclient.FriendItem{
		{LinkId: 11, Name: long, IShow: apiclient.LevelHistory, TheyShow: apiclient.LevelRatings, AcceptShares: true},
		{LinkId: 12, Name: "Боря", IShow: apiclient.LevelNone, TheyShow: apiclient.LevelNone},
	}}
	shares := []apiclient.IncomingShare{}
	for i := 0; i < 8; i++ {
		shares = append(shares, apiclient.IncomingShare{Id: int64(900000000 + i), FromName: long, Title: titleBrief(int64(i+1), long, nil, 0, "ongoing")})
	}
	diary := &apiclient.FriendDiary{Access: apiclient.LevelRatings, Items: []apiclient.FriendEntry{
		{Title: titleBrief(1, long, nil, 0, "ongoing"), Status: apiclient.Watching, Progress: 3, Rating: p(int32(9))},
	}}
	for name, v := range map[string]View{
		"friends":      friendsView("ru", list, 8),
		"friend":       friendView("ru", &list.Items[0]),
		"friend-diary": friendDiaryView("ru", long, 11, "a", 1, diary, false),
		"closed":       friendDiaryView("ru", "Боря", 12, "a", 1, &apiclient.FriendDiary{Access: apiclient.LevelNone}, false),
		"shares":       sharesView("ru", shares),
		"no-shares":    sharesView("ru", nil),
		"notice-1":     friendNoticeView(friendNotice{Kind: "invite_accepted", Friend: long}),
		"notice-2":     friendNoticeView(friendNotice{Kind: "share_received", Friend: long, Title: long}),
	} {
		checkScreen(t, name, v, maxText)
	}
	for _, id := range []string{"11", "9007199254740991"} {
		for _, d := range []string{
			cbData(actFriendOpen, id), cbData(actFriendLevel, id, "h"), cbData(actFriendAccept, id, "1"),
			cbData(actShareSend, id, id, "l.p.r.99"), cbData(actSharePick, id, "l.p.r.99"), cbData(actInviteYes, "abcdefghijklmnop"),
		} {
			if cb, ok := parseCallback(d); !ok || len(d) > maxCallbackData {
				t.Errorf("кнопка %q не проходит разбор или длиннее 64 байт: %+v", d, cb)
			}
		}
	}
	// у закрытого дневника — ни записей, ни счётчиков
	closed := texts(friendDiaryView("ru", "Боря", 12, "a", 1, &apiclient.FriendDiary{Access: apiclient.LevelNone}, false))
	if strings.ContainsAny(closed, "0123456789") {
		t.Errorf("при закрытом доступе в тексте не должно быть чисел: %q", closed)
	}
}

func TestInviteLinkPreviewsFirstAndAcceptsOnlyOnButton(t *testing.T) {
	b := friendsBot()
	b.onCommand(inviteCtx(b, "abcdefghijklmnop"), botmw.SessionFrom(inviteCtx(b, "abcdefghijklmnop")), "/start", "inv_abcdefghijklmnop")
	if got := b.api.friends().called("Accept"); got != 0 {
		t.Fatalf("переход по ссылке не должен принимать приглашение: %d вызовов Accept", got)
	}
	if b.api.friends().called("Preview:abcdefghijklmnop") != 1 || !strings.Contains(b.tg.shownText(), "Аня приглашает") {
		t.Fatalf("нужен предпросмотр с именем пригласившего: %q", b.tg.shownText())
	}
	b.press("uc:abcdefghijklmnop", 7, false)
	if b.api.friends().called("Accept:abcdefghijklmnop") != 1 || !strings.Contains(b.tg.shownText(), "вы теперь друзья") {
		t.Fatalf("после кнопки приглашение принято: %q", b.tg.shownText())
	}
	// /start без приглашения — обычное меню
	b2 := friendsBot()
	b2.say("/start")
	if b2.api.friends().called("Preview") != 0 {
		t.Fatal("обычный /start не должен трогать приглашения")
	}
}

func TestEveryInvalidInviteLooksTheSameAndDoesNotRevealWhy(t *testing.T) {
	var texts []string
	for _, ae := range []*apiclient.APIError{{Status: 404, Code: "invite_invalid", Detail: "expired"}, {Status: 404, Code: "invite_invalid", Detail: "blocked"}, {Status: 404, Code: "invite_invalid", Detail: "own code"}} {
		b := friendsBot()
		b.api.friends().err["Preview"] = ae
		ctx := inviteCtx(b, "abcdefghijklmnop")
		b.onCommand(ctx, botmw.SessionFrom(ctx), "/start", "inv_abcdefghijklmnop")
		texts = append(texts, b.tg.shownText())
	}
	for _, s := range texts[1:] {
		if s != texts[0] {
			t.Fatalf("причина отказа не должна быть видна: %q != %q", s, texts[0])
		}
	}
	if !strings.Contains(texts[0], "недействительно") || strings.Contains(texts[0], "blocked") || strings.Contains(texts[0], "expired") {
		t.Fatalf("текст отказа: %q", texts[0])
	}
}

func TestFriendActionsSendTargetValuesAndRepeatTapIsHarmless(t *testing.T) {
	b := friendsBot()
	b.press("up:11:h", 7, false)
	b.press("up:11:h", 7, false) // двойной тап: то же целевое значение
	b.press("ua:11:0", 7, false)
	fr := b.api.friends()
	if fr.called("Prefs:level=history") != 2 || fr.called("Prefs:accept=0") != 1 {
		t.Fatalf("уровни и приём передаются целевыми значениями: %v", fr.calls)
	}
	if !strings.Contains(b.tg.shownText(), "список, оценки и историю") {
		t.Fatalf("экран показывает ответ API: %q", b.tg.shownText())
	}
	// плохие значения — «устаревшая кнопка», в API не идём
	before := len(fr.calls)
	for _, d := range []string{"up:11:x", "up:abc:h", "ua:11:2", "uo:-5", "uw:0"} {
		b.press(d, 7, false)
	}
	if len(fr.calls) != before {
		t.Fatalf("испорченные кнопки не должны доходить до API: %v", fr.calls[before:])
	}
}

func TestRemovalAndBlockAskForConfirmationFirst(t *testing.T) {
	b := friendsBot()
	b.press("ur:11", 7, false)
	b.press("ub:11", 7, false)
	fr := b.api.friends()
	if fr.called("Remove")+fr.called("Block") != 0 {
		t.Fatalf("без подтверждения ничего не меняется: %v", fr.calls)
	}
	b.press("uy:11", 7, false)
	b.press("uq:11", 7, false)
	if fr.called("Remove") != 1 || fr.called("Block") != 1 {
		t.Fatalf("после подтверждения: %v", fr.calls)
	}
	if !strings.Contains(b.tg.shownText(), "ничего не узнает") {
		t.Fatalf("о блокировке сказано, что он не узнает: %q", b.tg.shownText())
	}
}

func TestFriendThatDisappearedLooksLikeAnyUnknownFriend(t *testing.T) {
	b := friendsBot()
	b.api.friends().err["Friend"] = notFound()
	for _, d := range []string{"uo:11", "ud:11", "ur:11"} {
		b.press(d, 7, false)
	}
	if got := b.tg.shownText(); !strings.Contains(got, "Друг не найден") || strings.Contains(strings.ToLower(got), "заблок") {
		t.Fatalf("единый ответ без причины: %q", got)
	}
}

func TestFriendDiaryIsShownAsTheAPIGaveItWithoutHiddenFields(t *testing.T) {
	b := friendsBot()
	b.api.friends().diary = &apiclient.FriendDiary{Access: apiclient.LevelList, Items: []apiclient.FriendEntry{
		{Title: titleBrief(1, "Берсерк", nil, 0, "released"), Status: apiclient.Watching, Progress: 3},
	}}
	b.press("ud:11", 7, false)
	got := b.tg.shownText() + lastKB(b)
	if !strings.Contains(got, "Берсерк") || strings.Contains(got, "★") {
		t.Fatalf("оценок нет, пока API их не отдал: %q", got)
	}
	// второй показ снова идёт в API: бот не кеширует данные друга
	b.press("ud:11", 7, false)
	if b.api.friends().called("Diary") != 2 {
		t.Fatalf("каждый показ — запрос к API: %v", b.api.friends().calls)
	}
	b.api.friends().diary = &apiclient.FriendDiary{Access: apiclient.LevelNone}
	b.press("ud:11", 7, false)
	if !strings.Contains(b.tg.shownText(), "ничего не показывает") {
		t.Fatalf("отзыв доступа виден сразу: %q", b.tg.shownText())
	}
}

func TestSharingFromTheCardAndAnsweringRecommendations(t *testing.T) {
	b := friendsBot()
	b.press("uk:7:m", 7, false)
	if !strings.Contains(b.tg.shownText(), "Кому отправить") {
		t.Fatalf("выбор друга: %q", b.tg.shownText())
	}
	b.api.card = cardFix(7, nil)
	b.press("uz:7:11:m", 7, false)
	if b.api.friends().called("Send") != 1 {
		t.Fatalf("отправка: %v", b.api.friends().calls)
	}
	// отказ API по недоступному тайтлу — без причины
	b.api.friends().err["Send"] = &apiclient.APIError{Status: 409, Code: "share_unavailable"}
	b.press("uz:7:11:m", 7, false)
	if got := b.tg.answers[len(b.tg.answers)-1]; got != "Этот тайтл отправить нельзя." {
		t.Fatalf("подсказка: %q", got)
	}
	// получатель: принять и отклонить
	b.api.friends().shares = []apiclient.IncomingShare{{Id: 5, FromName: "Аня", Title: titleBrief(9, "Ванпанчмен", nil, 0, "released")}}
	b.press("us", 7, false)
	if !strings.Contains(b.tg.shownText(), "Аня советует: Ванпанчмен") {
		t.Fatalf("экран рекомендаций: %q", b.tg.shownText())
	}
	b.press("uw:5", 7, false)
	b.press("un:5", 7, false)
	if b.api.friends().called("ShareAccept") != 1 || b.api.friends().called("ShareDecline") != 1 {
		t.Fatalf("ответы на рекомендации: %v", b.api.friends().calls)
	}
}

func TestFriendNoticeIsDeliveredOnceAndOnlyWithNameAndTitle(t *testing.T) {
	b := friendsBot()
	data := `{"kind":"share_received","ref_id":5,"friend":"Аня","title_id":9,"title":"Ванпанчмен","chat_id":4242,"lang":"ru","tz":"UTC"}`
	deliver(t, b, "f1", topicFriendNotice, data)
	deliver(t, b, "f1", topicFriendNotice, data) // повторная доставка
	if n := b.tg.sentCount(); n != 1 {
		t.Fatalf("повтор события не должен дублировать сообщение: %d", n)
	}
	if got := b.tg.shownText(); !strings.Contains(got, "Аня советует: Ванпанчмен") {
		t.Fatalf("текст уведомления: %q", got)
	}
	deliver(t, b, "f2", topicFriendNotice, `{"kind":"invite_accepted","friend":"Боря","chat_id":4242}`)
	if got := b.tg.shownText(); !strings.Contains(got, "Боря теперь в ваших друзьях") {
		t.Fatalf("уведомление о принятии: %q", got)
	}
	// испорченные события отбрасываются без ошибки (повторять бесполезно)
	for i, bad := range []string{`{}`, `{"kind":"hack","chat_id":1}`, `not json`, `{"kind":"share_received"}`} {
		before := b.tg.sentCount()
		deliver(t, b, "bad"+string(rune('a'+i)), topicFriendNotice, bad)
		if b.tg.sentCount() != before {
			t.Errorf("испорченное событие %q не должно ничего отправлять", bad)
		}
	}
}

func TestFriendNoticeToABlockedBotIsDroppedAndATransientErrorRetries(t *testing.T) {
	b := friendsBot()
	b.tg.sendErr = errors.New("Forbidden: bot was blocked by the user")
	data := `{"kind":"invite_accepted","friend":"Боря","chat_id":4242}`
	if err := b.handleDomainEvent(context.Background(), dubEvent("g1", topicFriendNotice, data)); err != nil {
		t.Fatalf("заблокированный бот — не ошибка: %v", err)
	}
	b.tg.sendErr = errors.New("telegram is down")
	if err := b.handleDomainEvent(context.Background(), dubEvent("g2", topicFriendNotice, data)); err == nil {
		t.Fatal("временный сбой должен вернуть ошибку, чтобы событие пришло снова")
	}
	b.tg.sendErr = nil
	if err := b.handleDomainEvent(context.Background(), dubEvent("g2", topicFriendNotice, data)); err != nil || b.tg.sentCount() != 1 {
		t.Fatalf("после сбоя повтор доставляет: err=%v sent=%d", err, b.tg.sentCount())
	}
}

func TestInviteLinkUsesTheBotNameWhenKnown(t *testing.T) {
	old := botUsername.Load()
	defer botUsername.Store(old)
	name := "anime_diary_bot"
	botUsername.Store(&name)
	if got := newTestBot().inviteLink(context.Background(), "abcdefghijklmnop"); got != "https://t.me/anime_diary_bot?start=inv_abcdefghijklmnop" {
		t.Fatalf("ссылка: %q", got)
	}
	empty := ""
	botUsername.Store(&empty)
	if got := newTestBot().inviteLink(context.Background(), "abcdefghijklmnop"); !strings.Contains(got, "inv_abcdefghijklmnop") {
		t.Fatalf("запасной вариант без имени бота: %q", got)
	}
}

func TestFriendScreenIsATableWithColoredButtonsAndNoBulletMarks(t *testing.T) {
	f := &apiclient.FriendItem{LinkId: 11, Name: "Борис Иванов", IShow: apiclient.LevelRatings, IShowCustom: true, TheyShow: apiclient.LevelHistory, AcceptShares: true}
	v := friendView("ru", f)
	// имя друга и все три строки — в таблице Rich, у каждой строки свой эмодзи
	for _, want := range []string{"<table", "Борис Иванов", ":friend:", ":upload:", ":import:", ":mail:", ":toggle_on:"} {
		if !strings.Contains(v.Rich, want) {
			t.Errorf("в таблице нет %q: %s", want, v.Rich)
		}
	}
	var level, danger, success []string
	for _, b := range allButtons(v) {
		if strings.Contains(b.Text, "●") {
			t.Errorf("выбранное отмечается цветом, не кружком: %q", b.Text)
		}
		switch b.Style {
		case styleDanger:
			danger = append(danger, b.Text)
		case styleSuccess:
			success = append(success, b.Text)
		}
		if strings.HasPrefix(b.Data, actFriendLevel+":") || b.Text == "оценки" {
			level = append(level, b.Text)
		}
	}
	if strings.Join(danger, "|") != ":trash: Удалить из друзей|:cancel: Заблокировать" {
		t.Errorf("красные: только «Удалить из друзей» и «Заблокировать»: %v", danger)
	}
	if !strings.Contains(strings.Join(success, "|"), "оценки") {
		t.Errorf("выбранный уровень (оценки) зелёный: %v", success)
	}
	// рекомендации выключены — переключатель с выключенным эмодзи и без зелёного цвета
	f.AcceptShares = false
	off := friendView("ru", f)
	if !strings.Contains(off.Rich, ":toggle_off:") {
		t.Errorf("выключено — эмодзи выключателя: %s", off.Rich)
	}
	for _, b := range allButtons(off) {
		if strings.Contains(b.Text, "Рекомендации") && (b.Style == styleSuccess || !strings.HasPrefix(b.Text, ":toggle_off:")) {
			t.Errorf("кнопка рекомендаций при выключенном приёме: %+v", b)
		}
	}
}

func TestFriendDiaryReusesTheOwnListScreen(t *testing.T) {
	d := &apiclient.FriendDiary{Access: apiclient.LevelList,
		Counts: apiclient.StatusCounts{Watching: 11, Completed: 2},
		Items: []apiclient.FriendEntry{
			{Title: titleBrief(1, "Берсерк", nil, 0, "released"), Status: apiclient.Watching, Progress: 3},
		},
		NextCursor: p("c2"),
	}
	v := friendDiaryView("ru", "Борис", 11, "a", 1, d, false)
	if !strings.Contains(v.Rich, "Борис") || !strings.Contains(v.Rich, "<table") || !strings.Contains(v.Rich, "Берсерк") {
		t.Errorf("шапка с именем и таблица записей, как у своего списка: %s", v.Rich)
	}
	var tabs, pager []string
	for _, b := range allButtons(v) {
		if strings.HasPrefix(b.Data, actFriendDiary+":11:") {
			tabs = append(tabs, b.Data)
		}
		if b.Data == "ud:11:a:2" {
			pager = append(pager, b.Data)
		}
		if strings.HasPrefix(b.Data, actList+":") || strings.HasPrefix(b.Data, actListGenre+":") {
			t.Errorf("вкладки, страницы и фильтры не должны вести в мой дневник: %q", b.Data)
		}
	}
	if len(tabs) < 6 || len(pager) != 1 {
		t.Errorf("шесть вкладок друга и «вперёд» на вторую страницу: tabs=%v pager=%v", tabs, pager)
	}
	// активная вкладка зелёная, счётчик вкладки «Смотрю» учитывает записи друга
	if !strings.Contains(v.Text, "13") {
		t.Errorf("счёт вкладки «Все» из counts: %q", v.Text)
	}
	if w := friendDiaryView("ru", "Борис", 11, "w", 1, d, false); !strings.Contains(w.Text, "Смотрю") || !strings.Contains(w.Text, "11") {
		t.Errorf("счёт вкладки «Смотрю»: %q", w.Text)
	}
	// старые кнопки «ud:<связь>» продолжают работать как первая страница «Все»
	if cb, ok := parseCallback("ud:11"); !ok || cb.Arg(1) != "a" || cb.Arg(2) != "1" {
		t.Errorf("прежняя кнопка: %+v %v", cb, ok)
	}
}

func TestFriendDiaryTabAndPageGoToTheAPI(t *testing.T) {
	b := friendsBot()
	b.api.friends().diary = &apiclient.FriendDiary{Access: apiclient.LevelList, Items: []apiclient.FriendEntry{
		{Title: titleBrief(1, "Берсерк", nil, 0, "released"), Status: apiclient.Watching, Progress: 3},
	}}
	b.press("ud:11:w:1", 7, false)
	if got := b.api.friends().lastDiaryStatus; got == nil || *got != apiclient.Watching {
		t.Errorf("вкладка «Смотрю» уходит фильтром статуса в API: %v", got)
	}
}
