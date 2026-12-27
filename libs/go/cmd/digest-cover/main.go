// Утилита подготовки JPEG для фоновой задачи API. В stdout пишем только изображение.
package main

import (
	"log"
	"os"

	"github.com/ametas/anime-digest/libs/go/digestcover"
)

func main() {
	args := os.Args[1:]
	arg := func(i int) string {
		if i < len(args) {
			return args[i]
		}
		return ""
	}
	var cover digestcover.Cover
	switch {
	case arg(0) == "--slide" && len(args) == 6:
		slide := digestcover.Slide{Poster: arg(1) == "poster", Author: arg(2), Title: arg(3), Label: arg(4), Score: arg(5)}
		if pictures := digestcover.ReadPosters(os.Stdin); len(pictures) > 0 {
			slide.Picture = pictures[0]
		}
		emit(digestcover.RenderSlide(slide))
		return
	// поза — последний, необязательный аргумент
	case arg(0) == "--rubric" && (len(args) == 5 || len(args) == 6):
		cover = digestcover.Cover{Author: arg(1), Headline: [2]string{arg(2), arg(3)}, Caption: arg(4), Pose: arg(5), Posters: digestcover.ReadPosters(os.Stdin)}
	case len(args) == 2 || len(args) == 3:
		cover = digestcover.Digest(arg(0), arg(1), arg(2))
	default:
		log.Fatal("expected author date [pose] or --rubric author line line caption [pose] or --slide frame|poster author title label score")
	}
	emit(digestcover.Render(cover))
}

func emit(data []byte, err error) {
	if err != nil {
		log.Fatal(err)
	}
	if _, err = os.Stdout.Write(data); err != nil {
		log.Fatal(err)
	}
}
