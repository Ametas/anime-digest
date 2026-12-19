// Package mascots — общая библиотека контуров маскотов: белые линии на прозрачном фоне, 1024 × 1536.
//
// Контур — только маска (альфа). Цвет задаёт тот, кто рисует: обложка утреннего дайджеста (bots/announcer)
// красит линии в цвет автора, сайт берёт те же файлы как CSS-маску в цвет акцента темы
// (web/apps/site/src/features/look/mascots.ts). Новый маскот — файл `<id>.webp` здесь и имя в переводах сайта.
// eyes.json — разметка глаз для свечения на сайте (docs/mascot-eye-glow.md), в координатах контура.
package mascots

import (
	"bytes"
	"embed"
	"fmt"
	"image"
	"io/fs"
	"sort"
	"strings"

	"golang.org/x/image/webp"
)

//go:embed *.webp
var files embed.FS

// Width и Height — размер каждого контура; в этих координатах размечены детали (например, глаза в docs/mascot-eye-glow.md).
const (
	Width  = 1024
	Height = 1536
)

// IDs — идентификаторы всех контуров по алфавиту.
func IDs() []string {
	entries, _ := fs.ReadDir(files, ".")
	ids := make([]string, 0, len(entries))
	for _, e := range entries {
		ids = append(ids, strings.TrimSuffix(e.Name(), ".webp"))
	}
	sort.Strings(ids)
	return ids
}

// Mask возвращает контур маскота; у картинки значим только альфа-канал.
func Mask(id string) (image.Image, error) {
	data, err := files.ReadFile(id + ".webp")
	if err != nil {
		return nil, fmt.Errorf("unknown mascot %q", id)
	}
	img, err := webp.Decode(bytes.NewReader(data))
	if err != nil {
		return nil, fmt.Errorf("decode mascot %q: %w", id, err)
	}
	return img, nil
}
