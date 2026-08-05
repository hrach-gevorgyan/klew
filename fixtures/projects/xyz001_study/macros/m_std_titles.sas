/*----------------------------------------------------------------------------
  Macro    : %std_titles
  Purpose  : The title block every table, listing and figure carries.
  Params   : num=   output number as it appears in the TLF shells
             text1= first title line
             text2= second title line, optional
             pop=   population label for the third line
  Example  : %std_titles(num=14.1.1, text1=Subject Disposition, pop=All Randomised Subjects);
  ----------------------------------------------------------------------------
  Called from every TLF program. It sets titles and nothing else — it reads
  no data and writes none, so however many programs call it, a mistake here
  produces a wrong heading and somebody notices before lunch.
  ----------------------------------------------------------------------------*/
%macro std_titles(num=, text1=, text2=, pop=);

   title1 j = l "Protocol XYZ001" j = r "Page ^{thispage} of ^{lastpage}";
   title2 j = c "Table &num";
   title3 j = c "&text1";
   %if %length(&text2) %then %do;
      title4 j = c "&text2";
   %end;
   title5 j = c "(&pop)";

%mend std_titles;
