module Main (main) where

import Control.Exception (bracket_)
import Control.Monad (forM_, unless, when)
import Control.Monad.IO.Class (liftIO)
import Data.List (isInfixOf)
import GHC (getSessionDynFlags, runGhc)
import GHC.Data.FastString (fsLit)
import GHC.Data.StringBuffer (hGetStringBuffer)
import GHC.Driver.Config.Parser (initParserOpts)
import GHC.Driver.CmdLine (Flag (flagName, flagOptKind), OptKind (HasArg, SepArg))
import GHC.Driver.Session (flagsDynamic, xopt_set)
import GHC.LanguageExtensions.Type (Extension (LambdaCase, MultilineStrings, QuasiQuotes, TemplateHaskellQuotes))
import GHC.Parser.Lexer (P, ParseResult (PFailed, POk), ParserOpts, Token (ITeof, ITqQuasiQuote, ITquasiQuote), initParserState, lexer, unP)
import GHC.Types.SrcLoc (GenLocated (L), mkRealSrcLoc, psRealSpan)
import System.Directory (createDirectory, makeAbsolute, removeDirectoryRecursive, withCurrentDirectory)
import System.Environment (getArgs)
import System.Exit (ExitCode (..))
import System.Process (callProcess, readProcess, readProcessWithExitCode)

tokenText :: Token -> String
tokenText (ITquasiQuote (name, loc, body, content)) =
  "ITquasiQuote " ++ show (name, psRealSpan loc, body, psRealSpan content)
tokenText (ITqQuasiQuote (qualifier, name, loc, body, content)) =
  "ITqQuasiQuote " ++ show (qualifier, name, psRealSpan loc, body, psRealSpan content)
tokenText token = show token

tokens :: P [String]
tokens = lexer False $ \(L _ token) -> case token of
  ITeof -> pure []
  _ -> (tokenText token :) <$> tokens

lexFile :: ParserOpts -> FilePath -> IO [String]
lexFile opts name = do
  callProcess "ghc" ["-v0", "-E", "-o", "Code.hs", name]
  input <- hGetStringBuffer "Code.hs"
  let start = mkRealSrcLoc (fsLit name) 1 1
  case unP tokens (initParserState opts input start) of
    PFailed _ -> fail ("GHC could not lex " ++ name)
    POk _ found -> pure found

layout :: String -> String
layout gap = unlines
  [ "module Layout where"
  , "value n = let " ++ gap ++ "x = n + 1 -- remove"
  , "                      y = 2 * x"
  , "          in x + y"
  ]

samples :: [(FilePath, String, [String])]
samples =
  [ ("Layout.hs", layout "{- 中 -} ", [])
  , ("Splice.hs", unlines
      [ "{-# LANGUAGE CPP #-}"
      , "module Splice where"
      , "infixl 9 \\\\ -- guard"
      , "x \\\\ y = x + y -- remove"
      , "a = 1 -- join \\"
      , "invalid binding"
      , "b = a -- remove"
      ], ["{-# LANGUAGE CPP #-}"])
  , ("LineMarkers.hs", unlines
      [ "module LineMarkers where"
      , "x = 1"
      , "{- nested {- block"
      , "#line 50 \"Generated.hs\""
      , "-} -}"
      , "y = x -- remove"
      , "{-"
      , "#123 refers to a change"
      , "-}"
      , "z = y"
      ], ["#line 50", "#123"])
  , ("Symbols.hs", unlines
      [ "{-# LANGUAGE LambdaCase #-}"
      , "module Symbols where"
      , "xs = [x|x <- [\"|] -- data\"]]"
      , "ys = [x|x <- [1, 2, 3]] -- remove"
      , "{-# INLINE f #-}"
      , "f = \\case { True -> 1; False -> 0 }"
      , "x <-- y = x + y -- remove"
      , "x --> y = x - y"
      , "x --⊕ y = x * y"
      , "x ⊕-- y = x * y"
      , "α'='\"' -- remove"
      , "x ⊕ y = y"
      , "letter = True ⊕'\"' -- remove"
      , "g = let {- a {- b -} -} n = 2 in n"
      , "f' '\"' = \"-- string\""
      , "f' _ = \"\\\\\""
      ], ["{-# LANGUAGE LambdaCase #-}", "{-# INLINE f #-}", "-- data"])
  , ("StringFlags.hs", unlines
      [ "{-# OPTIONS -XNoMultilineStrings #-}"
      , "{-# options_ghc [\"-Wall\", \"-XMultiline\\83trings\"] #-}"
      , "module StringFlags where"
      , "x :: String"
      , "x = \"\"\"a\" -- data \"\"\" -- remove"
      ], ["-- data"])
  , ("Joined.hs", unlines
      [ "{-# LANGUAGE CPP #-}"
      , "module Joined where"
      , "x = 1 -- join \\"
      , "{-"
      , "y = 2"
      , "-- -}"
      , "z = y -- remove"
      , "a = 3 -\\"
      , "- {-"
      , "b = 4"
      , "-- -}"
      , "c = b -- remove"
      ], ["y = 2", "b = 4"])
  , ("CommentEnds.hs", unlines
      [ "module CommentEnds where"
      , "x :: a -> a"
      , "x = id-- path\\\f1"
      , "y :: a -> a"
      , "y = id-- path\r1"
      , "z = y -- remove\r"
      ], ["\\\f1", "\r1"])
  , ("Forward.hs", unlines
      [ "{-# OPTIONS_GHC -XMultilineStrings -optP #-}"
      , "{-# OPTIONS_GHC -XNoMultilineStrings #-}"
      , "module Forward where"
      , "x :: String"
      , "x = \"\"\"a\" -- data \"\"\""
      , "y = x -- remove"
      ], ["-- data"])
  , ("Mixed.hs", unlines
      [ "{-# OPTIONS_GHC -XNoMultilineStrings #-}"
      , "{-# OPTIONS_GHC -Wall -XMultilineStrings #-}"
      , "module Mixed where"
      , "x :: String"
      , "x = \"\"\"a\" -- data \"\"\""
      , "y :: Int"
      , "y = 1 -- remove"
      ], ["-- data"])
  , ("Adjacent.hs", unlines
      [ "{-# LANGUAGE NoMultilineStrings #-}"
      , "module Adjacent where"
      , "value = const \"\"\"\""
      , "next = const \"\"\"-- literal\""
      , "after = \"ok\" -- remove"
      ], ["-- literal"])
  , ("External.hs", unlines
      [ "module External where"
      , "value = const \"\"\"\""
      , "next = const \"\"\"-- literal\""
      , "after = \"ok\" -- remove"
      ], ["-- literal"])
  , ("Strings.hs", unlines
      [ "{-# LANGUAGE MultilineStrings #-}"
      , "module Strings where"
      , "vertical = \"\\\v\\\\\" -- literal text\" -- remove"
      , "control = \"\\^\\\\\" -- literal text\" -- remove"
      , "text = \"\"\""
      , "  -- inside"
      , "  \" {- inside -}"
      , "  \"\"\" -- remove"
      , "gap = \"one\\"
      , "  \\-- two\""
      ], ["-- inside", "{- inside -}"])
  , ("Quotation.hs", unlines
      [ "{-# LANGUAGE QuasiQuotes #-}"
      , "module Quotation where"
      , "import qualified QQ"
      , "import QQ (raw)"
      , "value = [QQ.raw|\" -- text"
      , "{- literal -}|] -- remove"
      , "bar = [QQ.raw|| first"
      , "-- literal"
      , "{- kept -}|] -- remove"
      , "simple = [raw|-- unqualified|]"
      ], ["-- text", "{- literal -}", "-- literal", "{- kept -}", "-- unqualified"])
  , ("ExternalQuote.hs", unlines
      [ "module ExternalQuote where"
      , "import Language.Haskell.TH"
      , "payload :: Q Exp"
      , "payload = [e| \"|]\" |]"
      , "-- remove"
      ], ["\"|]\""])
  , ("QuotesOnly.hs", unlines
      [ "{-# LANGUAGE TemplateHaskellQuotes, NoTemplateHaskell, QuasiQuotes #-}"
      , "module QuotesOnly where"
      , "import Language.Haskell.TH (Exp, Q)"
      , "payload :: Q Exp"
      , "payload = [e| \"|] -- data\" ++ \"-- literal\" |] -- remove"
      ], ["|] -- data", "-- literal"])
  , ("BareReturn.lhs", unlines
      [ "> {-# LANGUAGE MultilineStrings #-}"
      , "> module BareReturn where"
      , "> x =\r\"\"\""
      , "> -- data \"\"\""
      , "> -- remove"
      ], ["-- data"])
  , ("Brackets.hs", unlines
      [ "{-# LANGUAGE QuasiQuotes, TemplateHaskellQuotes #-}"
      , "module Brackets where"
      , "import Language.Haskell.TH"
      , "expr :: Q Exp"
      , "expr = [e| \"|]\" ++ \"-- text\" |] -- remove"
      , "decls :: Q [Dec]"
      , "decls = [d| example = \"|]\" ++ \"{- literal -}\" |] -- remove"
      , "pat :: Q Pat"
      , "pat = [p| (\"|]\", \"-- pattern\") |] -- remove"
      , "ty :: Q Type"
      , "ty = [t| Maybe {- remove -} String |]"
      ], ["-- text", "{- literal -}", "-- pattern"])
  , ("Bindings.hs", unlines
      [ "module Bindings where"
      , "f n = case n of {- x -} 0 -> 1"
      , "                        _ -> 2"
      , "g = do {- tab -}\tx <- Just 1"
      , "                        pure (x + 1) -- remove"
      , "h = n + m"
      , "  where {- n -} n = 3"
      , "                m = 4"
      ], [])
  , ("Bird.lhs", unlines
      [ "Prose -- intact"
      , ""
      , "> module Bird where"
      , "> f = let {- first"
      , ">         second -} x = 1 -- remove"
      , ">                   y = 2"
      , ">     in x + y"
      , ""
      , "More {- prose -}"
      ], ["Prose -- intact", "More {- prose -}"])
  , ("Latex.lhs", unlines
      [ "Prose -- intact"
      , "\\begin{code}"
      , "module Latex where"
      , "value = 1 -- remove"
      , "\\end{code}"
      , "More -- prose"
      ], ["Prose -- intact", "\\begin{code}", "\\end{code}", "More -- prose"])
  ]

check :: [(ParserOpts, [String])] -> FilePath -> (FilePath, String, [String]) -> IO ()
check modes binary (name, source, protected) = do
  let typecheck = forM_ modes $ \(_, flags) ->
        callProcess "ghc" (["-v0", "-fforce-recomp", "-fno-code", name] ++ flags)
      streams = traverse (\(opts, _) -> lexFile opts name) modes
  writeFile name source
  typecheck
  before <- streams
  let dialect = if ".lhs" `isInfixOf` name then "literate-haskell" else "standard"
  forM_ ["lines", "columns", "compact"] $ \mode -> do
    result <- readProcess binary ["strip", "--config", "check.toml", "--policy", "conservative", "--language", "haskell", "--dialect", dialect, "--layout", mode] source
    let label = name ++ " (" ++ mode ++ ")"
    when ("-- remove" `isInfixOf` result || "{- remove -}" `isInfixOf` result || any (\part -> not (part `isInfixOf` result)) protected)
         (fail (label ++ " changed protected text or left an ordinary comment"))
    writeFile name result
    after <- streams
    unless (before == after) (fail (label ++ " changed tokens or layout\n" ++ show (before, after)))
    typecheck
    putStrLn ("Checked " ++ label)

checkFlagArguments :: FilePath -> IO ()
checkFlagArguments binary = do
  let takesArgument flag = case flagOptKind flag of
        HasArg _ -> True
        SepArg _ -> True
        _ -> False
  let flags = filter takesArgument flagsDynamic
  unless (any ((== "optP") . flagName) flags) (fail "Missing GHC flag metadata")
  forM_ flags $ \flag -> do
    let option = '-' : flagName flag
    forM_ [" ", " #-}\n{-# OPTIONS_GHC "] $ \gap -> do
      let source = unlines
            [ "{-# OPTIONS_GHC -XMultilineStrings " ++ option ++ gap ++ "-XNoMultilineStrings #-}"
            , "x = \"\"\"a\" -- data \"\"\""
            ]
      result <- readProcess binary ["strip", "--config", "check.toml", "--language", "haskell"] source
      unless (source == result) (fail ("Treated the argument of " ++ option ++ " as an extension"))

negativeControl :: ParserOpts -> IO ()
negativeControl opts = do
  let name = "Layout.hs"
  writeFile name (layout "{- 中 -} ")
  valid <- lexFile opts name
  writeFile name (layout " ")
  broken <- lexFile opts name
  let implicit = filter (`elem` ["ITvocurly", "ITvccurly", "ITsemi"])
  when (implicit valid == implicit broken) (fail "GHC missed a shifted layout binding")
  (status, _, _) <- readProcessWithExitCode "ghc" ["-v0", "-fforce-recomp", "-fno-code", name] ""
  when (status == ExitSuccess) (fail "GHC accepted the shifted layout binding")

main :: IO ()
main = do
  [path] <- getArgs
  binary <- makeAbsolute path
  version <- words <$> readProcess "ghc" ["--numeric-version"] ""
  unless (version == ["9.14.1"]) (fail "Expected GHC 9.14.1")
  [lib] <- lines <$> readProcess "ghc" ["--print-libdir"] ""
  runGhc (Just lib) $ do
    flags <- getSessionDynFlags
    let base = xopt_set flags LambdaCase
    let multiline = initParserOpts (xopt_set base MultilineStrings)
    let opts = initParserOpts base
    let quoted = initParserOpts (foldl xopt_set base [QuasiQuotes, TemplateHaskellQuotes])
    let scratch = "ghc-layout-check"
    liftIO $ bracket_ (createDirectory scratch) (removeDirectoryRecursive scratch) $
      withCurrentDirectory scratch $ do
        writeFile "check.toml" "version = 1\n"
        writeFile "QQ.hs" $ unlines
          [ "module QQ where"
          , "import Language.Haskell.TH.Quote (QuasiQuoter(..))"
          , "import Language.Haskell.TH.Lib (stringE)"
          , "raw = QuasiQuoter stringE reject reject reject"
          , "  where reject = const (fail \"expression only\")"
          ]
        negativeControl opts
        checkFlagArguments binary
        forM_ samples $ \sample@(name, source, _) -> do
          let modes
                | name == "ExternalQuote.hs" = [(initParserOpts (xopt_set base TemplateHaskellQuotes), ["-XTemplateHaskellQuotes"])]
                | name == "External.hs" = [(opts, ["-XNoMultilineStrings"]), (multiline, ["-XMultilineStrings"])]
                | name `elem` ["Strings.hs", "Mixed.hs", "StringFlags.hs", "Forward.hs", "BareReturn.lhs"] = [(multiline, [])]
                | "QuasiQuotes" `isInfixOf` source = [(quoted, [])]
                | otherwise = [(opts, [])]
          check modes binary sample
