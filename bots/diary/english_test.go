package main

import (
	"regexp"
	"strings"
	"testing"
	"time"

	"github.com/ametas/anime-digest/libs/go/i18n"
)

func TestEnglishTextsAreComplete(t *testing.T) {
	if gaps := i18n.Gaps("en"); len(gaps) != 0 {
		t.Errorf("английские тексты: %v", gaps)
	}
}

// Слова, которые код собирает сам (числительные, даты, номера серий), тоже на языке человека.
func TestEnglishNoticesHaveNoRussianWords(t *testing.T) {
	now := time.Date(2026, 12, 2, 10, 0, 0, 0, time.UTC)
	d := notifyData{DeliveryID: 3, TitleID: 7, Name: "Death Note", Episode: 8, Episodes: []float64{8, 9}, Phase: "before", MinutesBefore: 61, IsFinal: true, Lang: "en"}
	d.Dub = &struct {
		At time.Time `json:"at"`
	}{At: now.Add(48 * time.Hour)}
	manga7 := d
	manga7.Media, manga7.Phase, manga7.Dub = manga, "released", nil
	texts := []string{
		releaseNotifyView(d, now).Text, releaseNotifyView(manga7, now).Text, reminderView(d).Text,
		dubReleasedView("en", "Death Note", 8, 7).Text, leadText("en", 85), titlesOf("en", 1), importHelpView("en").Text, limitText("en", nil),
	}
	cyrillic := regexp.MustCompile(`\p{Cyrillic}`)
	for _, text := range texts {
		if cyrillic.MatchString(text) {
			t.Errorf("русские буквы: %q", text)
		}
	}
	for i, want := range map[int]string{0: "episodes 8 and 9 in 1 hour 1 minute", 1: "chapters 8 and 9", 4: "1 hour 25 minutes before release", 5: "1 title"} {
		if !strings.Contains(texts[i], want) {
			t.Errorf("%d: нет %q в %q", i, want, texts[i])
		}
	}
	if !strings.Contains(texts[0], "4 Dec at 10:00") {
		t.Errorf("дата озвучки: %q", texts[0])
	}
}
