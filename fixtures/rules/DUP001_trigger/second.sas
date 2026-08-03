/* DUP001 — the same severity recode in two programs. A change to one
   copy has to be made to both, and they drift when it is not. */
data work.second;
   set adam.adae;
   length aesevn 8 sevcat $ 20;
   if aesev = "MILD" then do;
      aesevn = 1;
      sevcat = "Grade 1";
   end;
   else if aesev = "MODERATE" then do;
      aesevn = 2;
      sevcat = "Grade 2";
   end;
   else if aesev = "SEVERE" then do;
      aesevn = 3;
      sevcat = "Grade 3";
   end;
   else do;
      aesevn = .;
      sevcat = "Not Graded";
   end;
run;
