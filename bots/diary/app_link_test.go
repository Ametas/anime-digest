package main

import (
	"strings"
	"testing"

	"github.com/ametas/anime-digest/libs/go/apiclient"
)

// Миниапп включён: в карточке и в меню есть кнопка, которая открывает нужный экран; выключен — кнопки нет.
func TestTheCardAndTheMenuLeadToTheMiniApp(t *testing.T) {
	has := func(v View, url string) bool {
		for _, r := range v.Rows {
			for _, b := range r {
				if url != "" && b.URL == url || url == "" && strings.Contains(b.URL, "startapp") {
					return true
				}
			}
		}
		return false
	}
	c := cardData{ID: 5, Name: "Т"}
	if has(cardView("ru", c, "", cardOpts{}), "") {
		t.Error("миниапп выключен, а кнопка есть")
	}
	c.AppURL = "https://t.me/hub?startapp=anime-5_bot-diary"
	for _, in := range []bool{false, true} {
		c.InDiary, c.Status = in, apiclient.Watching
		if !has(cardView("ru", c, "", cardOpts{}), c.AppURL) {
			t.Errorf("нет кнопки миниаппа (в дневнике: %v)", in)
		}
	}
}
