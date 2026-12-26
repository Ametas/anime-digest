package main

import (
	"context"
	"encoding/json"
	"strings"

	"github.com/ametas/anime-digest/libs/go/apiclient"
	"github.com/ametas/anime-digest/libs/go/botmw"
	"github.com/ametas/anime-digest/libs/go/i18n"
)

// Раздел «Аниме / Манга» (манга — это и манхва, маньхуа, ранобэ). Включена ли манга, решает API (`manga` в списке источников). Кнопки остаются без
// состояния: раздел записан в них самих регистром короткого кода. `w` — «Смотрю» в аниме, `W` — «Читаю» в манге; так же у периодов статистики и
// фильтров списка. Поэтому страницы, вкладки и «откуда пришли» работают в обоих разделах одним кодом, а старые кнопки по-прежнему открывают аниме.
const (
	anime = apiclient.MediaTypeAnime
	manga = apiclient.MediaTypeManga
)

// inSection — код кнопки в разделе.
func inSection(media apiclient.MediaType, code string) string {
	if media == manga {
		return strings.ToUpper(code)
	}
	return code
}

// sectionOf — раздел, записанный в коде кнопки, и сам код.
func sectionOf(code string) (apiclient.MediaType, string) {
	if lower := strings.ToLower(code); lower != code {
		return manga, lower
	}
	return anime, code
}

// listCode разбирает код вкладки списка: раздел и статус (пустой — «Все»).
func listCode(code string) (media apiclient.MediaType, status string, ok bool) {
	media, code = sectionOf(code)
	status, ok = statusCodes[code]
	return media, status, ok
}

// words — текст для раздела: у манги свой вариант ключа (`…_manga`: «Читаю», «Глава»), а где его нет, подходит общий.
func words(lang string, media apiclient.MediaType, key string, params ...any) string {
	if media == manga {
		own := key + "_manga"
		if text := i18n.T(lang, own, params...); text != own {
			return text
		}
	}
	return i18n.T(lang, key, params...)
}

// mediaOf — раздел тайтла: главы и тома API отдаёт только у манги.
func mediaOf(m *apiclient.MangaBrief) apiclient.MediaType {
	if m != nil {
		return manga
	}
	return anime
}

// unitsTotal — сколько у тайтла серий, а у манги глав (nil — неизвестно).
func unitsTotal(m *apiclient.MangaBrief, episodes *int32) *int32 {
	if m != nil {
		return m.ChaptersTotal
	}
	return episodes
}

// sectionOr — раздел экрана: пустое значение — аниме.
func sectionOr(m apiclient.MediaType) apiclient.MediaType {
	if m == manga {
		return manga
	}
	return anime
}

// mangaOn — включена ли манга; API не ответил — раздела нет, аниме работает как обычно.
func (b *Bot) mangaOn(ctx context.Context) bool {
	list, err := b.api.SearchSources(ctx)
	return err == nil && list != nil && list.Manga
}

// mediaRow — переключатель «Аниме / Манга»; data — данные кнопки раздела.
func mediaRow(lang string, active apiclient.MediaType, data func(apiclient.MediaType) string) []Button {
	var out []Button
	for _, m := range []apiclient.MediaType{anime, manga} {
		b := Button{Text: i18n.T(lang, "diary.media_"+string(m)), Data: data(m)}
		if m == active {
			b.Style = styleSuccess
		}
		out = append(out, b)
	}
	return out
}

// listMemAction — кнопка «список в том виде, в каком его оставили» в разделе.
func listMemAction(media apiclient.MediaType) string {
	if media == manga {
		return actMangaMem
	}
	return actListMem
}

// listMemory — вид списка раздела (вкладка, сортировка, фильтры). У аниме его помнит API, один на бот и сайт; у манги — бот: API хранит только вид списка аниме.
func (b *Bot) listMemory(ctx context.Context, s *botmw.Session, media apiclient.MediaType) (*apiclient.ListView, error) {
	if media != manga {
		return b.api.DiaryListView(ctx)
	}
	v := apiclient.ListView{Sort: apiclient.Recent}
	raw, ok, err := b.store.MangaView(ctx, s.TelegramID)
	if err == nil && ok {
		_ = json.Unmarshal([]byte(raw), &v)
	}
	return &v, nil
}

func (b *Bot) rememberList(ctx context.Context, s *botmw.Session, media apiclient.MediaType, v apiclient.ListView) error {
	if media != manga {
		_, err := b.api.DiarySetListView(ctx, v)
		return err
	}
	raw, err := json.Marshal(v)
	if err != nil {
		return err
	}
	return b.store.SetMangaView(ctx, s.TelegramID, string(raw))
}
