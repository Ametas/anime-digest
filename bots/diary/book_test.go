package main

import (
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
