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
	// поза — последний, необязательный аргумент
	case arg(0) == "--rubric" && (len(args) == 5 || len(args) == 6):
		cover = digestcover.Cover{Author: arg(1), Headline: [2]string{arg(2), arg(3)}, Caption: arg(4), Pose: arg(5), Posters: digestcover.ReadPosters(os.Stdin)}
	case len(args) == 2 || len(args) == 3:
		cover = digestcover.Digest(arg(0), arg(1), arg(2))
	default:
		log.Fatal("expected author date [pose] or --rubric author line line caption [pose]")
	}
	data, err := digestcover.Render(cover)
	if err != nil {
		log.Fatal(err)
	}
	if _, err = os.Stdout.Write(data); err != nil {
		log.Fatal(err)
	}
}
