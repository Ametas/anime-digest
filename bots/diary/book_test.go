package main

import (
	"strconv"
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

func frieren(c *apiclient.AnimeCoverage) *[]apiclient.AnimeSource {
	return &[]apiclient.AnimeSource{{Title: apiclient.TitleBrief{Id: 300, Name: "Фрирен", Kind: p("manga")}, Coverage: c}}
}

func season(c *apiclient.AnimeCoverage) *apiclient.TitleCard {
	return &apiclient.TitleCard{Title: apiclient.TitleDetails{Id: 7, Name: "Фрирен 2", ReleaseStatus: "released", EpisodesTotal: p(int32(10)), AdaptedFrom: frieren(c)}}
}

func TestTheAnimeCardTellsWhereToReadOn(t *testing.T) {
	v := cardView("ru", cardFromTitle(season(&apiclient.AnimeCoverage{To: p(80.0), Next: p(81.0), Total: p(int32(160)), Differs: true})), "m", cardOpts{})
	for _, text := range []string{v.Plain, v.Rich} {
		for _, want := range []string{"Манга, главы: ▰▰▰▰▰▱▱▱▱▱ 80 / 160 (MangaUpdates)", "Дальше читать с главы 81", "расходится с первоисточником"} {
			if !strings.Contains(text, want) {
				t.Errorf("в карточке нет %q: %q", want, text)
			}
		}
	}
	if b := buttonOf(v, "t:300:"); b == nil || !strings.Contains(b.Text, "Манга с главы 81") {
		t.Errorf("кнопка на мангу: %+v", v.Rows)
	}
}

func TestWhatIsNotKnownIsNotPromised(t *testing.T) {
	for name, c := range map[string]struct {
		coverage *apiclient.AnimeCoverage
		want     string
		absent   string
	}{
		"вся история": {&apiclient.AnimeCoverage{To: p(26.0), Total: p(int32(26))}, "рассказало всю историю", "Дальше читать"},
		"только том":  {&apiclient.AnimeCoverage{Volume: p(int32(9))}, "дошло до тома 9", "Дальше читать"},
		"ничего":      {nil, "", "главы"},
	} {
		v := cardView("ru", cardFromTitle(season(c.coverage)), "m", cardOpts{})
		if !strings.Contains(v.Plain, c.want) || strings.Contains(v.Plain, c.absent) {
			t.Errorf("%s: %q", name, v.Plain)
		}
		if buttonOf(v, "t:300:") == nil {
			t.Errorf("%s: кнопка на мангу есть всегда", name)
		}
	}
}

// Сезон досмотрен: ответ дневника первоисточника не содержит, бот спрашивает его сам и сразу зовёт читать дальше.
func TestFinishingASeasonInvitesToTheManga(t *testing.T) {
	b := newTestBot()
	e := entryFix(7, apiclient.Completed, 10, p(int32(10)))
	e.CompletedNow = true
	b.api.patchRes = e
	b.api.card = season(&apiclient.AnimeCoverage{To: p(80.0), Next: p(81.0)})
	b.press("p:7:10:m", 50, true)
	c := b.tg.captions[0]
	if !strings.Contains(c.Caption, "главы 81") || !strings.Contains(sprintMarkup(c.ReplyMarkup), "t:300:") {
		t.Errorf("досмотрели сезон: %q %v", c.Caption, c.ReplyMarkup)
	}
}

func buttonOf(v View, prefix string) *Button {
	for _, r := range v.Rows {
		for i := range r {
			if strings.HasPrefix(r[i].Data, prefix) {
				return &r[i]
			}
		}
	}
	return nil
}

func invited(fromStart bool, next *float64) *apiclient.TitleCard {
	card := season(&apiclient.AnimeCoverage{To: p(80.0), Next: next, Total: p(int32(160))})
	card.Invite = &apiclient.MangaInvite{Mascot: "kai", Line: "Открывай 81-ю, завтра обсудим!", MangaId: 300, Next: next, FromStart: fromStart}
	return card
}

func TestTheMascotCallsRightAfterTheLastEpisode(t *testing.T) {
	b := newTestBot()
	e := entryFix(7, apiclient.Completed, 10, p(int32(10)))
	e.CompletedNow = true
	b.api.patchRes, b.api.card = e, invited(false, p(81.0))
	b.press("p:7:10:m", 50, true)
	c := b.tg.captions[0]
	keys := sprintMarkup(c.ReplyMarkup)
	if !strings.Contains(c.Caption, "Кай") || !strings.Contains(c.Caption, "завтра обсудим") || strings.Contains(c.Caption, "Дальше читать") {
		t.Errorf("слова маскота: %q", c.Caption)
	}
	if strings.Index(keys, "iv:7:c:m") < 0 || strings.Index(keys, "iv:7:c:m") > strings.Index(keys, "rs:7:1:m") {
		t.Errorf("ответы маскоту стоят над оценкой: %s", keys)
	}
}

func TestAnswersToTheMascotDependOnWhatIsKnown(t *testing.T) {
	first := func(card *apiclient.TitleCard) string {
		for _, r := range cardView("ru", cardFromTitle(card), "m", cardOpts{}).Rows {
			if strings.HasPrefix(r[0].Data, "iv:") {
				return r[0].Data
			}
		}
		return ""
	}
	for want, card := range map[string]*apiclient.TitleCard{"iv:7:c:m": invited(false, p(81.0)), "iv:7:s:m": invited(true, p(81.0))} {
		if got := first(card); got != want {
			t.Errorf("главная кнопка: %q, ждём %q", got, want)
		}
	}
	if v := cardView("ru", cardFromTitle(invited(true, nil)), "m", cardOpts{}); buttonOf(v, "iv:7:c") != nil || buttonOf(v, "iv:7:s") == nil {
		t.Errorf("глава неизвестна: %+v", v.Rows)
	}
}

func TestAgreeingOpensTheMangaAndRefusingKeepsTheAnime(t *testing.T) {
	b := newTestBot()
	m := berserk(80, 0, "ongoing", nil, nil)
	m.KnownChapters = p(int32(80))
	b.api.invited = &apiclient.InviteAnswered{Line: p("Вот это я понимаю!"), Mascot: p(apiclient.Mascot("kai")), Entry: m}
	b.press("iv:7:c:m", 50, true)
	if b.api.called("AnswerMangaInvite:7:continue") != 1 {
		t.Fatalf("вызовы: %v", b.api.calls)
	}
	text, keys := b.tg.shownText(), sprintMarkup(lastCaptionMarkup(b))
	if !strings.Contains(text, "Кай") || !strings.Contains(text, "Главы 1–80 знакомы") || !strings.Contains(keys, "kr:") {
		t.Errorf("карточка манги: %q %s", text, keys)
	}
	if at, _ := b.store.NavCurrent(b.ctx(), testUser); at != "t:"+strconv.FormatInt(m.Title.Id, 10)+":c.7" {
		t.Errorf("текущий экран — карточка манги: %q", at)
	}

	b = newTestBot()
	b.api.card = season(&apiclient.AnimeCoverage{To: p(80.0), Next: p(81.0)})
	b.press("iv:7:l:m", 50, true)
	if b.api.called("AnswerMangaInvite:7:later") != 1 || !strings.Contains(b.tg.answers[0], "останется строкой") {
		t.Errorf("отказ: %v %v", b.api.calls, b.tg.answers)
	}
	b.press("iv:7:x:m", 50, true)
	if b.api.called("AnswerMangaInvite:7:") != 0 {
		t.Error("незнакомый ответ не отправляем")
	}
}

func TestKnownChaptersAreMarkedReadFromTheMangaCard(t *testing.T) {
	b := newTestBot()
	b.api.patchRes = berserk(80, 0, "ongoing", nil, nil)
	b.press("kr:2:m", 50, true)
	if b.api.called("MarkKnownRead:2") != 1 || strings.Contains(b.tg.shownText(), "знакомы") {
		t.Errorf("отметка: %v %q", b.api.calls, b.tg.shownText())
	}
}

// «Башня Бога»: главы считают внутри сезонов, и общий номер ничего бы не сказал.
func TestTheNextSeasonIsNamedInsteadOfACommonNumber(t *testing.T) {
	place := func(season int32, chapter float64) *apiclient.SeasonPlace {
		return &apiclient.SeasonPlace{Season: season, Chapter: chapter}
	}
	tower := func(next *apiclient.SeasonPlace) *apiclient.TitleCard {
		return season(&apiclient.AnimeCoverage{To: p(79.0), Next: p(80.0), Total: p(int32(652)), InSeason: &apiclient.InSeason{To: *place(1, 78), Next: next}})
	}
	v := cardView("ru", cardFromTitle(tower(place(2, 0))), "m", cardOpts{})
	if !strings.Contains(v.Text, "Дальше читать: сезон 2 с начала") || !strings.Contains(v.Text, "79 / 652") || strings.Contains(v.Text, "главы 80") {
		t.Errorf("карточка: %q", v.Text)
	}
	card := tower(place(2, 111))
	card.Invite = &apiclient.MangaInvite{Mascot: "rei", Line: "Начните оттуда.", MangaId: 300, Next: p(191.0)}
	b := buttonOf(cardView("ru", cardFromTitle(card), "m", cardOpts{}), "iv:7:c")
	if b == nil || !strings.Contains(b.Text, "Читать: сезон 2, глава 111") {
		t.Errorf("приглашение: %+v", b)
	}
}
