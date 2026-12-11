"""A recipe card: a name, what goes in, and the steps."""


class Card:
    def __init__(self, name, ingredients, steps):
        self.name = name
        self.ingredients = [item.strip().lower() for item in ingredients]
        self.steps = list(steps)

    def has(self, ingredient):
        return ingredient.strip().lower() in self.ingredients

    def printed(self):
        lines = [self.name, "-" * len(self.name)]
        lines += ["  " + item for item in self.ingredients]
        lines += [str(number) + ". " + step for number, step in enumerate(self.steps, 1)]
        return "\n".join(lines)
