
> Give a man a voxel, and you feed him for a day.
> Teach a man to voxel, and you feed him for a lifetime.

# Building a Voxel Game with Rust and Bevy

Learn how to build a voxel game using Rust and the Bevy game engine.

![](docs/img/chapter19.gif)

This guide explores the fundamentals of voxel-engine development, from representing blocks in a 3D world to generating meshes and building a chunk-based terrain system.
Each chapter explains the underlying concepts and design decisions, helping you understand how the systems work rather than simply copying code.

There's no shortage of voxel tutorials, so why write another one?
Because I don't want this to be just a recipe to follow.
It's easy to copy someone else's code and get the same result, but that doesn't necessarily teach you how to build or adapt it yourself.
If you've tried making a voxel game before, you might have come across the tutorials by _b3agz_.
I mention him because he describes the problem with many tutorials very well in [_This Channel is Dead_](https://youtu.be/g0V1JM9P4z8).
There's a difference between _showing_ someone how to do something and _teaching_ them how to do it.
I want these guides to do the latter: explain the ideas behind the code, help you understand the choices we're making, and give you room to work things out for yourself.
The goal is for you to leave with the skills to keep building, not with a project that only works as long as I keep writing and you keep following along.
I deliberately don't provide complete code snippets.
That means more effort on your part, but it should help you understand the code you end up writing.

We won't focus solely on making a perfect voxel engine from start to finish.
It gives us room to explore more than just generating a world of blocks.
Along the way, we'll build a telemetry web server, learn how simplex noise works, create an editor, and more.
We could use libraries, of course, but there's a lot of satisfaction in understanding something well enough to build it yourself.
If all you want is a voxel world, you could use a library like [bevy-voxel-world](https://crates.io/crates/bevy_voxel_world).

I'm no Bevy or game-design professional, so don't expect everything here to be optimal, or even correct.
Bevy is a fast-moving target, so some code may be out of date, and some solutions may not follow established Bevy conventions.
Treat this guide as a starting point, and feel free to suggest improvements in a GitHub issue.
If you find the guide useful, please star the repository, so I know to keep working on it.

Before starting, I recommend reading the [Bevy introduction](https://bevy.org/news/introducing-bevy).
It's a little outdated, but it still explains the core ideas well.
The _Entity Component System_ (ECS) is especially important, as it underpins everything Bevy does.

## AI Declaration

AI is becoming part of the development workflow, and I think it is better to learn how to use these tools than to fall behind professionally.
This project is also my first experience with Claude Code.
The way I use AI is driven by the curiosity I described above: discussing implementation approaches, exploring unfamiliar code and papers, and working through features I've designed.
I also use it for more mundane tasks, such as turning coding notes into rough chapter drafts.

I use AI as a collaborative tool, not as a replacement for learning or problem-solving.
After doing my own research, I describe what I want to achieve and how I want to approach it, and use AI to help with the implementation.
I review all generated code, because I don't trust AI to produce elegant or performant code on its own.
AI-generated text can serve as a placeholder, but the final tutorial text is always written by me.

## Chapters

The first five chapters are in a readable state.
The rest are placeholders, but they should still be sufficient to follow along.

1.  [Setting the scene](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter01.html)
2.  [Inspecting the world](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter02.html)
3.  [The first mesh](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter03.html)
4.  [Creating a chunk](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter04.html)
5.  [Multiple chunks](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter05.html)
6.  [Multiple voxel types](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter06.html)
7.  [Creating a player character](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter07.html)
8.  [Breaking and placing blocks](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter08.html)
9.  [Terrain Generation](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter09.html)
10. [Generating the world](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter10.html)
11. [Performance debugging](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter11.html)
12. [Editor and refactoring](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter12.html)
13. [Phase'd chunk generation](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter13.html)
14. [Serialization](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter14.html)
15. [Scaling voxel types](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter15.html)
16. [Trees, finally!](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter16.html)
17. [Pump up the noise](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter17.html)
18. [Shader programming](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter18.html)
19. [Marching cubes](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter19.html)
20. [Inventory](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter20.html)
21. [Structure editor](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter21.html)
22. [Mesh structures](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter22.html)
23. [Lighting](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter23.html)
24. [Shadows](https://jordyaaldering.github.io/bevy-voxel-game-tutorial/chapter24.html)
