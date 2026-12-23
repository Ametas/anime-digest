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

// Другие позы тех же маскотов для обложек канала: `poses/<id>_<поза>.webp`. Отдельно от списка, чтобы сайт не принял их за новых маскотов.
//
//go:embed poses/*.webp
var poses embed.FS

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

// Poses — коды дополнительных поз маскота по алфавиту.
func Poses(id string) []string {
	entries, _ := fs.ReadDir(poses, "poses")
	var codes []string
	for _, e := range entries {
		if code, ok := strings.CutPrefix(strings.TrimSuffix(e.Name(), ".webp"), id+"_"); ok {
			codes = append(codes, code)
		}
	}
	return codes
}

// Mask возвращает контур маскота; у картинки значим только альфа-канал.
func Mask(id string) (image.Image, error) {
	return load(files, id+".webp")
}

// Pose возвращает контур маскота в позе; пустой код — исходная поза, то же, что [Mask].
func Pose(id, pose string) (image.Image, error) {
	if pose == "" {
		return Mask(id)
	}
	return load(poses, "poses/"+id+"_"+pose+".webp")
}

func load(from embed.FS, name string) (image.Image, error) {
	data, err := from.ReadFile(name)
	if err != nil {
		return nil, fmt.Errorf("unknown mascot %q", name)
	}
	img, err := webp.Decode(bytes.NewReader(data))
	if err != nil {
		return nil, fmt.Errorf("decode mascot %q: %w", name, err)
	}
	return img, nil
}
