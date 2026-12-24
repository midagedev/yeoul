package yeoul

// Command is a program to start on a terminal of this machine.
type Command struct {
	// Args is the program and its arguments. None is the user's shell.
	Args []string
	// Env has texts NAME=VALUE that are added to the environment of this process.
	Env []string
	// Dir is where it starts. Empty is the home folder.
	Dir string
}
